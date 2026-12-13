use crate::*;

impl Client {
    pub async fn me(&self) -> Result<User, Error> {
        let request = self.request(Method::GET, &["me"]);
        Self::json(request).await
    }

    pub async fn settings(&self) -> Result<Settings, Error> {
        let request = self.request(Method::GET, &["me", "settings"]);
        Self::json(request).await
    }

    pub async fn update_settings(&self, input: &Settings) -> Result<Settings, Error> {
        let request = self.request(Method::PUT, &["me", "settings"]);
        Self::json(request.json(input)).await
    }

    pub async fn calendars(&self) -> Result<Vec<Calendar>, Error> {
        let request = self.request(Method::GET, &["calendars"]);
        Self::json(request).await
    }

    pub async fn create_calendar(&self, input: &CalendarInput) -> Result<Calendar, Error> {
        let request = self.request(Method::POST, &["calendars"]);
        Self::json(request.json(input)).await
    }

    pub async fn update_calendar(
        &self,
        id: &str,
        input: &CalendarInput,
    ) -> Result<Calendar, Error> {
        let request = self.request(Method::PUT, &["calendars", id]);
        Self::json(request.json(input)).await
    }

    pub async fn delete_calendar(&self, id: &str) -> Result<(), Error> {
        let request = self.request(Method::DELETE, &["calendars", id]);
        Self::send(request).await?;
        Ok(())
    }

    pub async fn calendar_grants(&self, id: &str) -> Result<Vec<Grant>, Error> {
        let request = self.request(Method::GET, &["calendars", id, "acl"]);
        Self::json(request).await
    }

    pub async fn update_calendar_grants(&self, id: &str, input: &[Grant]) -> Result<(), Error> {
        let request = self.request(Method::PUT, &["calendars", id, "acl"]);
        Self::send(request.json(input)).await?;
        Ok(())
    }

    pub async fn create_event(&self, input: &EventInput) -> Result<Event, Error> {
        let request = self.request(Method::POST, &["events"]);
        Self::json(request.json(input)).await
    }

    pub async fn event(&self, id: &str, instance_key: Option<&str>) -> Result<Event, Error> {
        let mut request = self.request(Method::GET, &["events", id]);
        if let Some(instance_key) = instance_key {
            request = request.query(&[("instanceKey", instance_key)]);
        }
        Self::json(request).await
    }

    pub async fn update_event(
        &self,
        id: &str,
        scope: Scope,
        instance_key: Option<&str>,
        input: &EventInput,
    ) -> Result<Event, Error> {
        let mut request = self
            .request(Method::PUT, &["events", id])
            .query(&[("scope", scope.as_str())]);
        if let Some(instance_key) = instance_key {
            request = request.query(&[("instanceKey", instance_key)]);
        }
        Self::json(request.json(input)).await
    }

    pub async fn delete_event(
        &self,
        id: &str,
        scope: Scope,
        instance_key: Option<&str>,
    ) -> Result<(), Error> {
        let mut request = self
            .request(Method::DELETE, &["events", id])
            .query(&[("scope", scope.as_str())]);
        if let Some(instance_key) = instance_key {
            request = request.query(&[("instanceKey", instance_key)]);
        }
        Self::send(request).await?;
        Ok(())
    }

    pub async fn almanac(&self, start: &str, end: &str) -> Result<Vec<Day>, Error> {
        let request = self
            .request(Method::GET, &["almanac"])
            .query(&[("start", start)])
            .query(&[("end", end)]);
        Self::json(request).await
    }

    pub async fn holidays_status(&self) -> Result<HolidayStatus, Error> {
        let request = self.request(Method::GET, &["holidays", "status"]);
        Self::json(request).await
    }

    pub async fn adjustments(&self) -> Result<Vec<Adjustment>, Error> {
        let request = self.request(Method::GET, &["adjustments"]);
        Self::json(request).await
    }

    pub async fn attendees(&self, id: &str) -> Result<Vec<Attendee>, Error> {
        let request = self.request(Method::GET, &["events", id, "attendees"]);
        Self::json(request).await
    }

    pub async fn rsvp(&self, id: &str) -> Result<Invitation, Error> {
        let request = self.request(Method::GET, &["events", id, "rsvp"]);
        Self::json(request).await
    }

    pub async fn respond(&self, id: &str, input: &Response) -> Result<(), Error> {
        let request = self.request(Method::PUT, &["events", id, "rsvp"]);
        Self::send(request.json(input)).await?;
        Ok(())
    }

    pub async fn propose(&self, id: &str, input: &Timed) -> Result<(), Error> {
        let request = self.request(Method::PUT, &["events", id, "proposal"]);
        Self::send(request.json(input)).await?;
        Ok(())
    }

    pub async fn pending_invitations(&self) -> Result<Vec<PendingInvitation>, Error> {
        let request = self.request(Method::GET, &["invitations", "pending"]);
        Self::json(request).await
    }

    pub async fn approve_invitation(
        &self,
        id: &str,
        trust_sender: bool,
    ) -> Result<ApprovalResult, Error> {
        let request = self.request(Method::POST, &["invitations", id, "approve"]);
        Self::json(request.json(&ApproveInvitationInput { trust_sender })).await
    }

    pub async fn reject_invitation(&self, id: &str) -> Result<ApprovalResult, Error> {
        let request = self.request(Method::POST, &["invitations", id, "reject"]);
        Self::json(request).await
    }

    pub async fn availability(&self, input: &AvailabilityInput) -> Result<Vec<Busy>, Error> {
        let request = self.request(Method::POST, &["availability"]);
        Self::json(request.json(input)).await
    }

    pub async fn suggestions(&self, input: &AvailabilityInput) -> Result<Vec<Range>, Error> {
        let request = self.request(Method::POST, &["suggestions"]);
        Self::json(request.json(input)).await
    }

    pub async fn people(&self, search: Option<&str>) -> Result<Vec<User>, Error> {
        let mut request = self.request(Method::GET, &["directory", "people"]);
        if let Some(search) = search {
            request = request.query(&[("search", search)]);
        }
        Self::json(request).await
    }

    pub async fn groups(&self, search: Option<&str>) -> Result<Vec<Group>, Error> {
        let mut request = self.request(Method::GET, &["directory", "groups"]);
        if let Some(search) = search {
            request = request.query(&[("search", search)]);
        }
        Self::json(request).await
    }

    pub async fn departments(&self, search: Option<&str>) -> Result<Vec<Department>, Error> {
        let mut request = self.request(Method::GET, &["directory", "departments"]);
        if let Some(search) = search {
            request = request.query(&[("search", search)]);
        }
        Self::json(request).await
    }

    pub async fn contacts(&self, search: Option<&str>) -> Result<Vec<Contact>, Error> {
        let mut request = self.request(Method::GET, &["contacts"]);
        if let Some(search) = search {
            request = request.query(&[("search", search)]);
        }
        Self::json(request).await
    }

    pub async fn create_contact(&self, input: &ContactInput) -> Result<Contact, Error> {
        let request = self.request(Method::POST, &["contacts"]);
        Self::json(request.json(input)).await
    }

    pub async fn update_contact(&self, id: &str, input: &ContactInput) -> Result<Contact, Error> {
        let request = self.request(Method::PUT, &["contacts", id]);
        Self::json(request.json(input)).await
    }

    pub async fn delete_contact(&self, id: &str) -> Result<(), Error> {
        let request = self.request(Method::DELETE, &["contacts", id]);
        Self::send(request).await?;
        Ok(())
    }

    pub async fn resources(&self) -> Result<Vec<Resource>, Error> {
        let request = self.request(Method::GET, &["resources"]);
        Self::json(request).await
    }

    pub async fn invitation(&self, token: &str) -> Result<Invitation, Error> {
        let request = self.request(Method::GET, &["invites", token]);
        Self::json(request).await
    }

    pub async fn respond_to_invitation(
        &self,
        token: &str,
        input: &Response,
    ) -> Result<Invitation, Error> {
        let request = self.request(Method::PUT, &["invites", token, "rsvp"]);
        Self::json(request.json(input)).await
    }

    pub async fn propose_for_invitation(&self, token: &str, input: &Timed) -> Result<(), Error> {
        let request = self.request(Method::PUT, &["invites", token, "proposal"]);
        Self::send(request.json(input)).await?;
        Ok(())
    }

    pub async fn import_invite_ics(
        &self,
        ics: &str,
        calendar_id: Option<&str>,
    ) -> Result<IcsInviteImportResult, Error> {
        let request = self.request(Method::POST, &["invites", "import-ics"]);
        Self::json(request.json(&IcsInviteImportInput {
            ics: ics.to_owned(),
            calendar_id: calendar_id.map(str::to_owned),
        }))
        .await
    }

    pub async fn subscriptions(&self) -> Result<Vec<CalendarSubscription>, Error> {
        let request = self.request(Method::GET, &["subscriptions"]);
        Self::json(request).await
    }

    pub async fn create_subscription(
        &self,
        input: &CalendarSubscriptionInput,
    ) -> Result<CalendarSubscription, Error> {
        let request = self.request(Method::POST, &["subscriptions"]);
        Self::json(request.json(input)).await
    }

    pub async fn refresh_subscription(&self, id: &str) -> Result<CalendarSubscription, Error> {
        let request = self.request(Method::POST, &["subscriptions", id, "refresh"]);
        Self::json(request).await
    }

    pub async fn delete_subscription(&self, id: &str) -> Result<(), Error> {
        let request = self.request(Method::DELETE, &["subscriptions", id]);
        Self::send(request).await?;
        Ok(())
    }

    pub async fn import_timetable(
        &self,
        calendar_id: &str,
        input: &TimetableImportInput,
    ) -> Result<TimetableImportResult, Error> {
        let request = self.request(Method::POST, &["calendars", calendar_id, "timetable"]);
        Self::json(request.json(input)).await
    }
}
