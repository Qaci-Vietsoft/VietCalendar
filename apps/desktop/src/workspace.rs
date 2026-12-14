//! The workspace the app shows: the device store (device and linked calendars) with the optional
//! F-Eco server source layered on top, so every calendar lives in one sidebar list.

use crate::cache::{EventRevision, QueuedMutation};
use crate::data::{Calendar, CalendarGroup, CalendarSource, MutationOutcome, Occurrence};
use crate::local::{AccountGroup, AccountRequest, DeviceSource, GroupCalendar, ProviderKind};
use crate::org::{
    AddPersonOutcome, OrgPerson, OrgProvider, OrgSearchGroup, OrgSearchStatus, OrgSource,
    SubjectAvailability, is_personal_google_email, is_personal_microsoft_email,
};
use crate::people::{FollowedPerson, PersonOverlay};
use chrono::{NaiveDate, NaiveDateTime};
use std::collections::HashMap;
use vietcal_client::{
    Attendee, AvailabilityInput, Busy, CalendarSubscription, CalendarSubscriptionInput, Contact,
    ContactInput, Department, Event as ApiEvent, EventInput, Grant, Group, ImportResult,
    Invitation, Range, Resource, Response, Scope, Timed as ApiTimed, TimetableImportInput,
    TimetableImportResult, User,
};
use vietcal_store::AccountId;

pub struct Workspace {
    device: DeviceSource,
    feco: Option<Box<dyn CalendarSource>>,
    feco_label: String,
}

impl Workspace {
    pub fn new(device: DeviceSource) -> Self {
        Self {
            device,
            feco: None,
            feco_label: "F-Eco".to_string(),
        }
    }

    pub fn set_feco_label(&mut self, label: String) {
        self.feco_label = label;
    }

    fn calendar_is_feco(&self, id: &str) -> bool {
        self.feco
            .as_ref()
            .is_some_and(|f| f.list_calendars().iter().any(|c| c.id == id))
    }

    fn event_is_feco(&self, id: &str) -> bool {
        self.feco.is_some() && !self.device.owns_event(id)
    }
}

impl CalendarSource for Workspace {
    fn list_calendars(&self) -> Vec<Calendar> {
        let mut all = self.device.list_calendars();
        if let Some(f) = &self.feco {
            all.extend(f.list_calendars());
        }
        all
    }

    fn account_groups(&self) -> Vec<AccountGroup> {
        let mut groups = self.device.account_groups();
        if let Some(f) = &self.feco {
            let calendars: Vec<GroupCalendar> = f
                .list_calendars()
                .into_iter()
                .filter(|c| c.group == CalendarGroup::Mine && c.resource_id.is_none())
                .map(|c| GroupCalendar {
                    writable: matches!(
                        c.effective_role,
                        crate::data::EffectiveRole::Edit | crate::data::EffectiveRole::Manage
                    ),
                    id: c.id,
                    name: c.name,
                    selected: true,
                })
                .collect();
            groups.push(AccountGroup {
                key: "feco".to_string(),
                account: None,
                label: self.feco_label.clone(),
                kind: ProviderKind::FEco,
                state: vietcal_store::SyncState::Idle,
                last_success: None,
                unsynced: 0,
                calendars,
            });
        }
        groups
    }

    fn list_occurrences(&self, start: NaiveDate, end: NaiveDate) -> Vec<Occurrence> {
        let mut all = self.device.list_occurrences(start, end);
        if let Some(f) = &self.feco {
            all.extend(f.list_occurrences(start, end));
        }
        all
    }

    fn collaboration_enabled(&self) -> bool {
        self.feco.is_some()
    }

    fn attach_feco(&mut self, source: Box<dyn CalendarSource>) {
        self.feco = Some(source);
    }

    fn detach_feco(&mut self) {
        self.feco = None;
    }

    fn unsynced_count(&self, calendar_id: &str) -> usize {
        self.device.unsynced_count(calendar_id)
    }

    fn sync_failure(&self) -> Option<String> {
        self.device.sync_failure()
    }

    fn retry_sync(&mut self) {
        self.device.retry_sync();
    }

    fn set_calendar_visible(&mut self, calendar_id: &str, visible: bool) {
        self.device.set_calendar_visible(calendar_id, visible);
    }
    fn set_calendar_color(&mut self, calendar_id: &str, hex: &str) {
        self.device.set_calendar_color(calendar_id, hex);
    }
    fn last_used_calendar(&self) -> Option<String> {
        self.device.last_used_calendar()
    }
    fn set_last_used_calendar(&mut self, calendar_id: &str) {
        self.device.set_last_used_calendar(calendar_id);
    }
    fn take_pending_choice(&mut self) -> Option<String> {
        self.device.take_pending_choice()
    }

    fn connect_account(&mut self, request: AccountRequest) {
        self.device.connect_account(request);
    }
    fn take_connect_result(&mut self) -> Option<Result<(), String>> {
        self.device.take_connect_result()
    }
    fn refresh_account(&mut self, account: AccountId) {
        self.device.refresh_account(account);
    }
    fn remove_account(&mut self, account: AccountId) {
        self.device.remove_account(account);
    }
    fn select_account_calendars(&mut self, account: AccountId, selected: Vec<String>) {
        self.device.select_account_calendars(account, selected);
    }
    fn take_remove_result(&mut self) -> Option<Result<(), String>> {
        self.device.take_remove_result()
    }

    fn ensure_range(&mut self, start: NaiveDate, end: NaiveDate, ctx: &egui::Context) {
        self.device.ensure_range(start, end, ctx);
        if let Some(f) = &mut self.feco {
            f.ensure_range(start, end, ctx);
        }
    }

    fn poll(&mut self) -> bool {
        let a = self.device.poll();
        let b = self.feco.as_mut().is_some_and(|f| f.poll());
        a || b
    }

    fn is_loading(&self) -> bool {
        self.device.is_loading() || self.feco.as_ref().is_some_and(|f| f.is_loading())
    }

    fn error(&self) -> Option<&str> {
        self.device
            .error()
            .or_else(|| self.feco.as_ref().and_then(|f| f.error()))
    }

    fn refresh(&mut self, ctx: &egui::Context) {
        self.device.refresh(ctx);
        if let Some(f) = &mut self.feco {
            f.refresh(ctx);
        }
    }

    fn get_cached_event(&self, event_id: &str) -> Option<ApiEvent> {
        self.device.get_cached_event(event_id).or_else(|| {
            self.feco
                .as_ref()
                .and_then(|f| f.get_cached_event(event_id))
        })
    }

    fn fetch_event(&mut self, event_id: &str, instance_key: Option<&str>, ctx: &egui::Context) {
        if self.event_is_feco(event_id) {
            if let Some(f) = &mut self.feco {
                f.fetch_event(event_id, instance_key, ctx);
            }
        } else {
            self.device.fetch_event(event_id, instance_key, ctx);
        }
    }

    fn take_fetched_event(&mut self) -> Option<ApiEvent> {
        self.device
            .take_fetched_event()
            .or_else(|| self.feco.as_mut().and_then(|f| f.take_fetched_event()))
    }

    fn create_event(&mut self, input: EventInput, ctx: &egui::Context) {
        if self.calendar_is_feco(&input.calendar_id) {
            if let Some(f) = &mut self.feco {
                f.create_event(input, ctx);
            }
        } else {
            self.device.create_event(input, ctx);
        }
    }

    fn update_event(
        &mut self,
        event_id: &str,
        scope: Scope,
        instance_key: Option<&str>,
        input: EventInput,
        previous: Option<ApiEvent>,
        ctx: &egui::Context,
    ) {
        if self.event_is_feco(event_id) {
            if let Some(f) = &mut self.feco {
                f.update_event(event_id, scope, instance_key, input, previous, ctx);
            }
        } else {
            self.device
                .update_event(event_id, scope, instance_key, input, previous, ctx);
        }
    }

    fn delete_event(
        &mut self,
        event_id: &str,
        scope: Scope,
        instance_key: Option<&str>,
        previous: Option<ApiEvent>,
        ctx: &egui::Context,
    ) {
        if self.event_is_feco(event_id) {
            if let Some(f) = &mut self.feco {
                f.delete_event(event_id, scope, instance_key, previous, ctx);
            }
        } else {
            self.device
                .delete_event(event_id, scope, instance_key, previous, ctx);
        }
    }

    fn take_mutation(&mut self) -> Option<MutationOutcome> {
        self.device
            .take_mutation()
            .or_else(|| self.feco.as_mut().and_then(|f| f.take_mutation()))
    }

    // --- F-Eco collaboration (empty without a session) ---
    fn directory_people(&self) -> &[User] {
        self.feco.as_ref().map_or(&[], |f| f.directory_people())
    }
    fn directory_groups(&self) -> &[Group] {
        self.feco.as_ref().map_or(&[], |f| f.directory_groups())
    }
    fn directory_departments(&self) -> &[Department] {
        self.feco
            .as_ref()
            .map_or(&[], |f| f.directory_departments())
    }
    fn contacts(&self) -> &[Contact] {
        self.feco.as_ref().map_or(&[], |f| f.contacts())
    }
    fn create_contact(&mut self, input: ContactInput, ctx: &egui::Context) {
        if let Some(f) = &mut self.feco {
            f.create_contact(input, ctx);
        }
    }
    fn update_contact(&mut self, id: &str, input: ContactInput, ctx: &egui::Context) {
        if let Some(f) = &mut self.feco {
            f.update_contact(id, input, ctx);
        }
    }
    fn delete_contact(&mut self, id: &str, ctx: &egui::Context) {
        if let Some(f) = &mut self.feco {
            f.delete_contact(id, ctx);
        }
    }
    fn take_contact_feedback(&mut self) -> Option<Result<String, String>> {
        self.feco.as_mut().and_then(|f| f.take_contact_feedback())
    }
    fn resources(&self) -> &[Resource] {
        self.feco.as_ref().map_or(&[], |f| f.resources())
    }
    fn search_people(&mut self, query: &str, ctx: &egui::Context) {
        if let Some(f) = &mut self.feco {
            f.search_people(query, ctx);
        }
    }
    fn searched_people(&self) -> Option<&[User]> {
        self.feco.as_ref().and_then(|f| f.searched_people())
    }
    fn org_search_people(&mut self, query: &str, ctx: &egui::Context) {
        if let Some(f) = &mut self.feco {
            f.org_search_people(query, ctx);
        }
    }
    fn org_search_groups(&self, query: &str) -> Vec<OrgSearchGroup> {
        let mut groups = Vec::new();
        if let Some(f) = &self.feco {
            groups.extend(f.org_search_groups(query));
        }
        for acc in self.device.account_groups() {
            match acc.kind {
                ProviderKind::Google => {
                    let status = if is_personal_google_email(&acc.label) {
                        OrgSearchStatus::PersonalUnsupported {
                            account_email: acc.label.clone(),
                        }
                    } else if matches!(acc.state, vietcal_store::SyncState::Offline) {
                        OrgSearchStatus::Offline
                    } else {
                        OrgSearchStatus::ConsentRequired
                    };
                    groups.push(OrgSearchGroup {
                        source: OrgSource::google_workspace(acc.key),
                        label: OrgProvider::GoogleWorkspace.display_label().to_string(),
                        status,
                        people: Vec::new(),
                    });
                }
                ProviderKind::Microsoft => {
                    let status = if is_personal_microsoft_email(&acc.label) {
                        OrgSearchStatus::PersonalUnsupported {
                            account_email: acc.label.clone(),
                        }
                    } else if matches!(acc.state, vietcal_store::SyncState::Offline) {
                        OrgSearchStatus::Offline
                    } else {
                        OrgSearchStatus::ConsentRequired
                    };
                    groups.push(OrgSearchGroup {
                        source: OrgSource::microsoft_365(acc.key),
                        label: OrgProvider::Microsoft365.display_label().to_string(),
                        status,
                        people: Vec::new(),
                    });
                }
                _ => {}
            }
        }
        if groups.is_empty() {
            groups.push(OrgSearchGroup {
                source: OrgSource::vietcalendar("signed-out"),
                label: OrgProvider::VietCalendar.display_label().to_string(),
                status: OrgSearchStatus::ConsentRequired,
                people: Vec::new(),
            });
        }
        groups
    }
    fn org_add_person(
        &mut self,
        source: &OrgSource,
        person: &OrgPerson,
        ctx: &egui::Context,
    ) -> Option<AddPersonOutcome> {
        if let Some(f) = &mut self.feco {
            f.org_add_person(source, person, ctx)
        } else {
            None
        }
    }
    fn org_request_consent(&mut self, source: &OrgSource, ctx: &egui::Context) {
        if let Some(f) = &mut self.feco {
            f.org_request_consent(source, ctx);
        }
    }
    fn org_free_busy(
        &mut self,
        start: NaiveDateTime,
        end: NaiveDateTime,
        subjects: &[String],
        ctx: &egui::Context,
    ) {
        if let Some(f) = &mut self.feco {
            f.org_free_busy(start, end, subjects, ctx);
        }
    }
    fn org_take_free_busy(&mut self) -> Option<HashMap<String, SubjectAvailability>> {
        self.feco.as_mut().and_then(|f| f.org_take_free_busy())
    }
    fn fetch_calendar_grants(&mut self, calendar_id: &str, ctx: &egui::Context) {
        if let Some(f) = &mut self.feco {
            f.fetch_calendar_grants(calendar_id, ctx);
        }
    }
    fn get_calendar_grants(&self, calendar_id: &str) -> Option<Result<&[Grant], &str>> {
        self.feco
            .as_ref()
            .and_then(|f| f.get_calendar_grants(calendar_id))
    }
    fn update_calendar_grants(
        &mut self,
        calendar_id: &str,
        grants: Vec<Grant>,
        ctx: &egui::Context,
    ) {
        if let Some(f) = &mut self.feco {
            f.update_calendar_grants(calendar_id, grants, ctx);
        }
    }
    fn take_grants_feedback(&mut self) -> Option<Result<String, String>> {
        self.feco.as_mut().and_then(|f| f.take_grants_feedback())
    }
    fn fetch_attendees(&mut self, event_id: &str, ctx: &egui::Context) {
        if let Some(f) = &mut self.feco {
            f.fetch_attendees(event_id, ctx);
        }
    }
    fn get_attendees(&self, event_id: &str) -> Option<&[Attendee]> {
        self.feco.as_ref().and_then(|f| f.get_attendees(event_id))
    }
    fn fetch_rsvp(&mut self, event_id: &str, ctx: &egui::Context) {
        if let Some(f) = &mut self.feco {
            f.fetch_rsvp(event_id, ctx);
        }
    }
    fn get_rsvp(&self, event_id: &str) -> Option<&Invitation> {
        self.feco.as_ref().and_then(|f| f.get_rsvp(event_id))
    }
    fn respond_rsvp(&mut self, event_id: &str, response: Response, ctx: &egui::Context) {
        if let Some(f) = &mut self.feco {
            f.respond_rsvp(event_id, response, ctx);
        }
    }
    fn propose_time(&mut self, event_id: &str, proposal: ApiTimed, ctx: &egui::Context) {
        if let Some(f) = &mut self.feco {
            f.propose_time(event_id, proposal, ctx);
        }
    }
    fn take_rsvp_feedback(&mut self) -> Option<Result<String, String>> {
        self.feco.as_mut().and_then(|f| f.take_rsvp_feedback())
    }
    fn list_invitations(&self) -> Vec<Occurrence> {
        self.feco
            .as_ref()
            .map(|f| f.list_invitations())
            .unwrap_or_default()
    }
    fn fetch_overlays(
        &mut self,
        people: &[FollowedPerson],
        start: NaiveDate,
        end: NaiveDate,
        with_busy: bool,
        ctx: &egui::Context,
    ) {
        if let Some(f) = &mut self.feco {
            f.fetch_overlays(people, start, end, with_busy, ctx);
        }
    }
    fn get_overlays(&self) -> &[PersonOverlay] {
        self.feco.as_ref().map_or(&[], |f| f.get_overlays())
    }
    fn check_availability(&mut self, input: AvailabilityInput, tag: String, ctx: &egui::Context) {
        if let Some(f) = &mut self.feco {
            f.check_availability(input, tag, ctx);
        }
    }
    fn take_availability(&mut self, tag: &str) -> Option<Result<Vec<Busy>, String>> {
        self.feco.as_mut().and_then(|f| f.take_availability(tag))
    }
    fn fetch_suggestions(&mut self, input: AvailabilityInput, ctx: &egui::Context) {
        if let Some(f) = &mut self.feco {
            f.fetch_suggestions(input, ctx);
        }
    }
    fn take_suggestions(&mut self) -> Option<Result<Vec<Range>, String>> {
        self.feco.as_mut().and_then(|f| f.take_suggestions())
    }

    // --- import / export, routed by calendar ---
    fn export_ics(&mut self, calendar_id: &str, ctx: &egui::Context) {
        if self.calendar_is_feco(calendar_id) {
            if let Some(f) = &mut self.feco {
                f.export_ics(calendar_id, ctx);
            }
        } else {
            self.device.export_ics(calendar_id, ctx);
        }
    }
    fn take_ics_export(&mut self) -> Option<Result<(String, String), String>> {
        self.device
            .take_ics_export()
            .or_else(|| self.feco.as_mut().and_then(|f| f.take_ics_export()))
    }
    fn import_ics(&mut self, calendar_id: &str, source: String, ctx: &egui::Context) {
        if self.calendar_is_feco(calendar_id) {
            if let Some(f) = &mut self.feco {
                f.import_ics(calendar_id, source, ctx);
            }
        } else {
            self.device.import_ics(calendar_id, source, ctx);
        }
    }
    fn take_ics_import(&mut self) -> Option<Result<ImportResult, String>> {
        self.device
            .take_ics_import()
            .or_else(|| self.feco.as_mut().and_then(|f| f.take_ics_import()))
    }
    fn subscriptions(&self) -> &[CalendarSubscription] {
        self.feco.as_ref().map_or(&[], |f| f.subscriptions())
    }
    fn create_subscription(&mut self, input: CalendarSubscriptionInput, ctx: &egui::Context) {
        if let Some(f) = &mut self.feco {
            f.create_subscription(input, ctx);
        }
    }
    fn refresh_subscription(&mut self, id: &str, ctx: &egui::Context) {
        if let Some(f) = &mut self.feco {
            f.refresh_subscription(id, ctx);
        }
    }
    fn delete_subscription(&mut self, id: &str, ctx: &egui::Context) {
        if let Some(f) = &mut self.feco {
            f.delete_subscription(id, ctx);
        }
    }
    fn take_subscription_feedback(&mut self) -> Option<Result<String, String>> {
        self.feco
            .as_mut()
            .and_then(|f| f.take_subscription_feedback())
    }
    fn import_timetable(
        &mut self,
        calendar_id: &str,
        input: TimetableImportInput,
        ctx: &egui::Context,
    ) {
        if self.calendar_is_feco(calendar_id) {
            if let Some(f) = &mut self.feco {
                f.import_timetable(calendar_id, input, ctx);
            }
        } else {
            self.device.import_timetable(calendar_id, input, ctx);
        }
    }
    fn take_timetable_import(&mut self) -> Option<Result<TimetableImportResult, String>> {
        self.device
            .take_timetable_import()
            .or_else(|| self.feco.as_mut().and_then(|f| f.take_timetable_import()))
    }

    fn all_occurrences(&self) -> &[Occurrence] {
        let device = self.device.all_occurrences();
        if device.is_empty() {
            self.feco.as_ref().map_or(&[], |f| f.all_occurrences())
        } else {
            device
        }
    }
    fn events_cache(&self) -> &HashMap<String, ApiEvent> {
        match &self.feco {
            Some(f) if self.device.events_cache().is_empty() => f.events_cache(),
            _ => self.device.events_cache(),
        }
    }

    // --- F-Eco offline queue / conflicts / history ---
    fn is_offline(&self) -> bool {
        self.feco.as_ref().is_some_and(|f| f.is_offline())
    }
    fn set_offline_simulated(&mut self, offline: bool) {
        if let Some(f) = &mut self.feco {
            f.set_offline_simulated(offline);
        }
    }
    fn pending_mutations_count(&self) -> usize {
        self.feco
            .as_ref()
            .map_or(0, |f| f.pending_mutations_count())
    }
    fn sync_pending(&mut self, ctx: &egui::Context) {
        if let Some(f) = &mut self.feco {
            f.sync_pending(ctx);
        }
    }
    fn active_conflict(&self) -> Option<&QueuedMutation> {
        self.feco.as_ref().and_then(|f| f.active_conflict())
    }
    fn resolve_conflict(&mut self, keep_local: bool, ctx: &egui::Context) {
        if let Some(f) = &mut self.feco {
            f.resolve_conflict(keep_local, ctx);
        }
    }
    fn list_event_history(&self, event_id: &str) -> Vec<EventRevision> {
        self.feco
            .as_ref()
            .map(|f| f.list_event_history(event_id))
            .unwrap_or_default()
    }
    fn restore_event_revision(&mut self, rev: &EventRevision, ctx: &egui::Context) {
        if let Some(f) = &mut self.feco {
            f.restore_event_revision(rev, ctx);
        }
    }
}
