#import <EventKit/EventKit.h>
#import <Foundation/Foundation.h>
#include <stdlib.h>
#include <string.h>

static BOOL authorize(EKEventStore *store, BOOL prompt) {
    EKAuthorizationStatus status = [EKEventStore authorizationStatusForEntityType:EKEntityTypeEvent];
    if (@available(macOS 14.0, *)) {
        if (status == EKAuthorizationStatusFullAccess) return YES;
    } else if (status == EKAuthorizationStatusAuthorized) {
        return YES;
    }
    if (!prompt || status != EKAuthorizationStatusNotDetermined) return NO;
    __block BOOL granted = NO;
    dispatch_semaphore_t semaphore = dispatch_semaphore_create(0);
    void (^finish)(BOOL, NSError *) = ^(BOOL allowed, NSError *error) {
        granted = allowed && !error;
        dispatch_semaphore_signal(semaphore);
    };
    if (@available(macOS 14.0, *)) {
        [store requestFullAccessToEventsWithCompletion:finish];
    } else {
        [store requestAccessToEntityType:EKEntityTypeEvent completion:finish];
    }
    return dispatch_semaphore_wait(semaphore, dispatch_time(DISPATCH_TIME_NOW, 120 * NSEC_PER_SEC)) == 0 && granted;
}

static NSString *version(EKEvent *event) {
    return [NSString stringWithFormat:@"%.6f", event.lastModifiedDate.timeIntervalSince1970];
}

static NSString *remoteId(EKEvent *event) {
    // The identifier can be shared by occurrences of a recurring series.
    if (event.hasRecurrenceRules || event.isDetached) {
        return [NSString stringWithFormat:@"%@\n%.6f", event.eventIdentifier, (event.occurrenceDate ?: event.startDate).timeIntervalSince1970];
    }
    return event.eventIdentifier;
}

static EKEvent *eventById(EKEventStore *store, EKCalendar *calendar, NSString *identifier) {
    NSArray *parts = [identifier componentsSeparatedByString:@"\n"];
    EKEvent *event = [store eventWithIdentifier:parts.firstObject];
    if (parts.count == 1) {
        return [event.calendar.calendarIdentifier isEqualToString:calendar.calendarIdentifier] ? event : nil;
    }
    NSDate *anchor = [NSDate dateWithTimeIntervalSince1970:[parts[1] doubleValue]];
    NSPredicate *query = [store predicateForEventsWithStartDate:[anchor dateByAddingTimeInterval:-86400]
                                                        endDate:[anchor dateByAddingTimeInterval:86400] calendars:@[calendar]];
    for (EKEvent *candidate in [store eventsMatchingPredicate:query]) {
        if ([remoteId(candidate) isEqualToString:identifier]) return candidate;
    }
    return nil;
}

static NSDateFormatter *formatter(NSString *zone, NSString *format) {
    NSDateFormatter *result = [[NSDateFormatter alloc] init];
    result.locale = [[NSLocale alloc] initWithLocaleIdentifier:@"en_US_POSIX"];
    result.calendar = [[NSCalendar alloc] initWithCalendarIdentifier:NSCalendarIdentifierGregorian];
    result.timeZone = [NSTimeZone timeZoneWithName:zone] ?: [NSTimeZone timeZoneForSecondsFromGMT:0];
    result.dateFormat = format;
    return result;
}

static NSDictionary *record(EKEvent *event) {
    NSISO8601DateFormatter *iso = [[NSISO8601DateFormatter alloc] init];
    NSString *zone = event.timeZone.name ?: NSTimeZone.localTimeZone.name;
    NSDateFormatter *day = formatter(zone, @"yyyy-MM-dd");
    NSMutableDictionary *item = [@{
        @"id": remoteId(event),
        @"changeKey": version(event),
        @"subject": event.title ?: @"(Không có tiêu đề)",
        @"originalStartTimeZone": zone,
        @"start": @{@"dateTime":[iso stringFromDate:event.startDate], @"timeZone":@"UTC"},
        @"end": @{@"dateTime":[iso stringFromDate:event.endDate], @"timeZone":@"UTC"},
        @"isAllDay": @(event.allDay),
        @"showAs": event.availability == EKEventAvailabilityFree ? @"free" : @"busy",
        @"body": @{@"content":event.notes ?: @""},
        @"location": @{@"displayName":event.location ?: @""},
    } mutableCopy];
    if (event.allDay) {
        item[@"start"] = @{@"dateTime":[[day stringFromDate:event.startDate] stringByAppendingString:@"T00:00:00"], @"timeZone":zone};
        item[@"end"] = @{@"dateTime":[[day stringFromDate:event.endDate] stringByAppendingString:@"T00:00:00"], @"timeZone":zone};
    }
    EKAlarm *alarm = event.alarms.firstObject;
    if (alarm && !alarm.absoluteDate && alarm.relativeOffset <= 0) {
        item[@"isReminderOn"] = @YES;
        item[@"reminderMinutesBeforeStart"] = @((NSInteger)(-alarm.relativeOffset / 60));
    }
    return item;
}

static BOOL applyRecurrence(EKEvent *event, id recurrence, NSTimeZone *zone) {
    if (![recurrence isKindOfClass:NSDictionary.class]) return YES;
    NSDictionary *pattern = recurrence[@"pattern"];
    NSDictionary *range = recurrence[@"range"];
    NSString *type = pattern[@"type"];
    NSDictionary *frequencies = @{@"daily":@(EKRecurrenceFrequencyDaily), @"weekly":@(EKRecurrenceFrequencyWeekly),
        @"absoluteMonthly":@(EKRecurrenceFrequencyMonthly), @"relativeMonthly":@(EKRecurrenceFrequencyMonthly),
        @"absoluteYearly":@(EKRecurrenceFrequencyYearly), @"relativeYearly":@(EKRecurrenceFrequencyYearly)};
    NSNumber *frequency = frequencies[type];
    if (!frequency) return NO;
    EKRecurrenceEnd *end = nil;
    if ([range[@"type"] isEqualToString:@"numbered"]) {
        end = [EKRecurrenceEnd recurrenceEndWithOccurrenceCount:[range[@"numberOfOccurrences"] unsignedIntegerValue]];
    } else if ([range[@"type"] isEqualToString:@"endDate"]) {
        NSDate *date = [formatter(zone.name, @"yyyy-MM-dd HH:mm:ss") dateFromString:[range[@"endDate"] stringByAppendingString:@" 23:59:59"]];
        if (!date) return NO;
        end = [EKRecurrenceEnd recurrenceEndWithEndDate:date];
    }
    NSArray *weekdays = @[@"sunday",@"monday",@"tuesday",@"wednesday",@"thursday",@"friday",@"saturday"];
    NSMutableArray *days = [NSMutableArray array];
    for (NSString *day in pattern[@"daysOfWeek"]) {
        NSUInteger index = [weekdays indexOfObject:day];
        if (index == NSNotFound) return NO;
        [days addObject:[EKRecurrenceDayOfWeek dayOfWeek:(EKWeekday)(index + 1)]];
    }
    NSNumber *month = pattern[@"month"];
    NSNumber *day = pattern[@"dayOfMonth"];
    NSDictionary *positions = @{@"first":@1, @"second":@2, @"third":@3, @"fourth":@4, @"last":@-1};
    NSString *index = pattern[@"index"];
    NSNumber *position = index ? positions[index] : nil;
    EKRecurrenceRule *rule = [[EKRecurrenceRule alloc] initRecurrenceWithFrequency:frequency.integerValue
        interval:[pattern[@"interval"] integerValue] daysOfTheWeek:days.count ? days : nil
        daysOfTheMonth:day ? @[day] : nil monthsOfTheYear:month ? @[month] : nil
        weeksOfTheYear:nil daysOfTheYear:nil setPositions:position ? @[position] : nil end:end];
    [event addRecurrenceRule:rule];
    return YES;
}

static NSDictionary *run(NSDictionary *input) {
    EKEventStore *store = [[EKEventStore alloc] init];
    NSString *action = input[@"action"];
    BOOL discovering = [action isEqualToString:@"discover"];
    BOOL prompt = discovering && [input[@"prompt"] boolValue];
    if (prompt && [EKEventStore authorizationStatusForEntityType:EKEntityTypeEvent] == EKAuthorizationStatusNotDetermined) {
        NSString *key = @"NSCalendarsUsageDescription";
        if (@available(macOS 14.0, *)) key = @"NSCalendarsFullAccessUsageDescription";
        if (![[NSBundle.mainBundle objectForInfoDictionaryKey:key] length]) return @{@"status":@"unconfigured"};
    }
    if (!authorize(store, prompt)) return @{@"status":@"denied"};
    if (discovering) {
        NSMutableArray *calendars = [NSMutableArray array];
        for (EKCalendar *calendar in [store calendarsForEntityType:EKEntityTypeEvent]) {
            [calendars addObject:@{@"id":calendar.calendarIdentifier,@"name":calendar.title,@"writable":@(calendar.allowsContentModifications)}];
        }
        return @{@"status":@"ok",@"items":calendars};
    }
    EKCalendar *calendar = [store calendarWithIdentifier:input[@"calendar"]];
    if (!calendar) return @{@"status":@"missing"};
    if ([action isEqualToString:@"pull"]) {
        NSDate *from = [NSDate dateWithTimeIntervalSince1970:[input[@"from"] doubleValue]];
        NSDate *to = [NSDate dateWithTimeIntervalSince1970:[input[@"to"] doubleValue]];
        NSMutableArray *items = [NSMutableArray array];
        // EventKit limits each predicate to four years.
        for (NSDate *start = from; [start compare:to] == NSOrderedAscending;) {
            NSDate *end = [start dateByAddingTimeInterval:365 * 86400 * 3.0];
            if ([end compare:to] == NSOrderedDescending) end = to;
            NSPredicate *query = [store predicateForEventsWithStartDate:start endDate:end calendars:@[calendar]];
            for (EKEvent *event in [store eventsMatchingPredicate:query]) {
                if (event.eventIdentifier && event.startDate && event.endDate) [items addObject:record(event)];
            }
            start = end;
        }
        return @{@"status":@"ok",@"items":items};
    }
    NSString *identifier = input[@"id"];
    EKEvent *event = identifier ? eventById(store, calendar, identifier) : nil;
    if ([action isEqualToString:@"version"]) {
        return event ? @{@"status":@"ok",@"id":remoteId(event),@"version":version(event)} : @{@"status":@"missing"};
    }
    if (!calendar.allowsContentModifications) return @{@"status":@"readonly"};
    if (identifier && !event) return @{@"status":@"missing"};
    if (event && ![version(event) isEqualToString:input[@"version"]]) return @{@"status":@"conflict"};
    NSDictionary *fields = input[@"event"];
    NSError *error = nil;
    if ([action isEqualToString:@"delete"]) {
        if (![store removeEvent:event span:EKSpanThisEvent commit:YES error:&error]) return @{@"status":@"error"};
        return @{@"status":@"ok"};
    }
    NSString *zone = fields[@"start"][@"timeZone"];
    NSDate *start = [formatter(zone, @"yyyy-MM-dd'T'HH:mm:ss") dateFromString:fields[@"start"][@"dateTime"]];
    NSDate *end = [formatter(zone, @"yyyy-MM-dd'T'HH:mm:ss") dateFromString:fields[@"end"][@"dateTime"]];
    if (!start || !end) return @{@"status":@"error"};
    if (!event) {
        NSString *marker = [@"x-vietcalendar-operation:" stringByAppendingString:input[@"operation"]];
        NSPredicate *query = [store predicateForEventsWithStartDate:[start dateByAddingTimeInterval:-86400]
                                                            endDate:[start dateByAddingTimeInterval:86400] calendars:@[calendar]];
        for (EKEvent *candidate in [store eventsMatchingPredicate:query]) {
            if ([candidate.URL.absoluteString isEqualToString:marker]) {
                return @{@"status":@"ok",@"id":remoteId(candidate),@"version":version(candidate)};
            }
        }
        event = [EKEvent eventWithEventStore:store];
        event.calendar = calendar;
        event.URL = [NSURL URLWithString:marker];
    }
    event.timeZone = [NSTimeZone timeZoneWithName:zone];
    event.startDate = start;
    event.endDate = end;
    event.allDay = [fields[@"isAllDay"] boolValue];
    event.title = fields[@"subject"];
    event.notes = fields[@"body"][@"content"];
    event.location = fields[@"location"][@"displayName"];
    EKEventAvailability availability = [fields[@"showAs"] isEqualToString:@"free"] ? EKEventAvailabilityFree : EKEventAvailabilityBusy;
    if (calendar.supportedEventAvailabilities & (1 << availability)) event.availability = availability;
    event.alarms = [fields[@"isReminderOn"] boolValue]
        ? @[[EKAlarm alarmWithRelativeOffset:-60 * [fields[@"reminderMinutesBeforeStart"] doubleValue]]] : nil;
    if (!identifier && !applyRecurrence(event, fields[@"recurrence"], event.timeZone)) return @{@"status":@"error"};
    if (![store saveEvent:event span:EKSpanThisEvent commit:YES error:&error] || !event.eventIdentifier) return @{@"status":@"error"};
    return @{@"status":@"ok",@"id":remoteId(event),@"version":version(event)};
}

char *vietcal_eventkit(const char *json) {
    @autoreleasepool {
        @try {
            NSDictionary *input = [NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:json length:strlen(json)] options:0 error:NULL];
            NSData *data = [NSJSONSerialization dataWithJSONObject:run(input) options:0 error:NULL];
            NSString *result = [[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding];
            return result ? strdup(result.UTF8String) : NULL;
        } @catch (NSException *exception) {
            return NULL;
        }
    }
}

void vietcal_eventkit_free(char *value) {
    free(value);
}
