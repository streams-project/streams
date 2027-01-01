//! `contract.v1` account, auth, device, and profile conversions.

use contract::account::{
    Account, AccountExport, AccountUpdate, AvatarPicture, AvatarSet, AvatarSets, CodeSend,
    CodeSent, CodeSignIn, Confirm, Confirmed, Consent, DeviceCardAnswer, DeviceCardRequest,
    DeviceCode, DeviceCodeRequest, DeviceDecision, DeviceList, DeviceSession, DeviceTokenAnswer,
    DeviceTokenRequest, Done, EmailChange, PasswordChange, PasswordSignIn, PhoneChange, PinSet,
    Profile, ProfileCreate, ProfileEnter, ProfileEntered, ProfileLimits, ProfileList,
    ProfileSettings, ProfileTransfer, ProfileUpdate, RecoveryFinish, RecoveryStart, RefreshRequest,
    SignOut, SignUp, SignedIn,
};
use contract::client::CapabilityCard;

use crate::contract as p;
use crate::convert::common::{
    device_class_in, device_class_out, device_poll_out, opt_device_poll_in, screen_name_in,
    screen_name_out,
};
use crate::convert::{ConvertError, ProtoWire, map_opt, map_opt_ref, map_slice, map_vec, req};
use crate::validate as v;

impl ProtoWire for Done {
    type Proto = p::Done;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Done {
            done: Some(self.done),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::done(&wire)?;
        Ok(Self {
            done: req(wire.done, "Done.done")?,
        })
    }
}

impl ProtoWire for PasswordSignIn {
    type Proto = p::PasswordSignIn;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::PasswordSignIn {
            email: Some(self.email.clone()),
            password: Some(self.password.clone()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::password_sign_in(&wire)?;
        Ok(Self {
            email: req(wire.email, "PasswordSignIn.email")?,
            password: req(wire.password, "PasswordSignIn.password")?,
        })
    }
}

impl ProtoWire for CodeSend {
    type Proto = p::CodeSend;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::CodeSend {
            email: Some(self.email.clone()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::code_send(&wire)?;
        Ok(Self {
            email: req(wire.email, "CodeSend.email")?,
        })
    }
}

impl ProtoWire for CodeSent {
    type Proto = p::CodeSent;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::CodeSent {
            expires_in: Some(self.expires_in),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::code_sent(&wire)?;
        Ok(Self {
            expires_in: req(wire.expires_in, "CodeSent.expires_in")?,
        })
    }
}

impl ProtoWire for CodeSignIn {
    type Proto = p::CodeSignIn;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::CodeSignIn {
            email: Some(self.email.clone()),
            code: Some(self.code.clone()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::code_sign_in(&wire)?;
        Ok(Self {
            email: req(wire.email, "CodeSignIn.email")?,
            code: req(wire.code, "CodeSignIn.code")?,
        })
    }
}

impl ProtoWire for SignUp {
    type Proto = p::SignUp;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::SignUp {
            email: Some(self.email.clone()),
            password: Some(self.password.clone()),
            first_name: Some(self.first_name.clone()),
            last_name: Some(self.last_name.clone()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::sign_up(&wire)?;
        Ok(Self {
            email: req(wire.email, "SignUp.email")?,
            password: req(wire.password, "SignUp.password")?,
            first_name: req(wire.first_name, "SignUp.first_name")?,
            last_name: req(wire.last_name, "SignUp.last_name")?,
        })
    }
}

impl ProtoWire for SignedIn {
    type Proto = p::SignedIn;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::SignedIn {
            user_id: Some(self.user_id.clone()),
            email: Some(self.email.clone()),
            access_token: Some(self.access_token.clone()),
            refresh_token: Some(self.refresh_token.clone()),
            expires_in: Some(self.expires_in),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::signed_in(&wire)?;
        Ok(Self {
            user_id: req(wire.user_id, "SignedIn.user_id")?,
            email: req(wire.email, "SignedIn.email")?,
            access_token: req(wire.access_token, "SignedIn.access_token")?,
            refresh_token: req(wire.refresh_token, "SignedIn.refresh_token")?,
            expires_in: req(wire.expires_in, "SignedIn.expires_in")?,
        })
    }
}

impl ProtoWire for RefreshRequest {
    type Proto = p::RefreshRequest;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::RefreshRequest {
            refresh_token: Some(self.refresh_token.clone()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::refresh_request(&wire)?;
        Ok(Self {
            refresh_token: req(wire.refresh_token, "RefreshRequest.refresh_token")?,
        })
    }
}

impl ProtoWire for SignOut {
    type Proto = p::SignOut;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::SignOut {
            everywhere: Some(self.everywhere),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::sign_out(&wire)?;
        Ok(Self {
            everywhere: req(wire.everywhere, "SignOut.everywhere")?,
        })
    }
}

impl ProtoWire for Confirm {
    type Proto = p::Confirm;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Confirm {
            password: self.password.clone(),
            code: self.code.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        Ok(Self {
            password: wire.password,
            code: wire.code,
        })
    }
}

impl ProtoWire for Confirmed {
    type Proto = p::Confirmed;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Confirmed {
            valid_s: Some(self.valid_s),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::confirmed(&wire)?;
        Ok(Self {
            valid_s: req(wire.valid_s, "Confirmed.valid_s")?,
        })
    }
}

impl ProtoWire for RecoveryStart {
    type Proto = p::RecoveryStart;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::RecoveryStart {
            email: Some(self.email.clone()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::recovery_start(&wire)?;
        Ok(Self {
            email: req(wire.email, "RecoveryStart.email")?,
        })
    }
}

impl ProtoWire for RecoveryFinish {
    type Proto = p::RecoveryFinish;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::RecoveryFinish {
            email: Some(self.email.clone()),
            code: Some(self.code.clone()),
            new_password: Some(self.new_password.clone()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::recovery_finish(&wire)?;
        Ok(Self {
            email: req(wire.email, "RecoveryFinish.email")?,
            code: req(wire.code, "RecoveryFinish.code")?,
            new_password: req(wire.new_password, "RecoveryFinish.new_password")?,
        })
    }
}

impl ProtoWire for DeviceCodeRequest {
    type Proto = p::DeviceCodeRequest;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::DeviceCodeRequest {
            device_name: Some(self.device_name.clone()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::device_code_request(&wire)?;
        Ok(Self {
            device_name: req(wire.device_name, "DeviceCodeRequest.device_name")?,
        })
    }
}

impl ProtoWire for DeviceCode {
    type Proto = p::DeviceCode;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::DeviceCode {
            device_code: Some(self.device_code.clone()),
            user_code: Some(self.user_code.clone()),
            verification_uri: Some(self.verification_uri.clone()),
            verification_uri_complete: Some(self.verification_uri_complete.clone()),
            expires_in: Some(self.expires_in),
            interval: Some(self.interval),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::device_code(&wire)?;
        Ok(Self {
            device_code: req(wire.device_code, "DeviceCode.device_code")?,
            user_code: req(wire.user_code, "DeviceCode.user_code")?,
            verification_uri: req(wire.verification_uri, "DeviceCode.verification_uri")?,
            verification_uri_complete: req(
                wire.verification_uri_complete,
                "DeviceCode.verification_uri_complete",
            )?,
            expires_in: req(wire.expires_in, "DeviceCode.expires_in")?,
            interval: req(wire.interval, "DeviceCode.interval")?,
        })
    }
}

impl ProtoWire for DeviceTokenRequest {
    type Proto = p::DeviceTokenRequest;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::DeviceTokenRequest {
            device_code: Some(self.device_code.clone()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::device_token_request(&wire)?;
        Ok(Self {
            device_code: req(wire.device_code, "DeviceTokenRequest.device_code")?,
        })
    }
}

impl ProtoWire for DeviceTokenAnswer {
    type Proto = p::DeviceTokenAnswer;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::DeviceTokenAnswer {
            signed_in: map_opt_ref(self.signed_in.as_ref(), SignedIn::to_proto)?,
            poll: self.poll.map(device_poll_out).transpose()?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::device_token_answer(&wire)?;
        Ok(Self {
            signed_in: map_opt(wire.signed_in, SignedIn::from_proto)?,
            poll: opt_device_poll_in(wire.poll)?,
        })
    }
}

impl ProtoWire for DeviceDecision {
    type Proto = p::DeviceDecision;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::DeviceDecision {
            user_code: Some(self.user_code.clone()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::device_decision(&wire)?;
        Ok(Self {
            user_code: req(wire.user_code, "DeviceDecision.user_code")?,
        })
    }
}

impl ProtoWire for DeviceCardRequest {
    type Proto = p::DeviceCardRequest;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::DeviceCardRequest {
            device_key: Some(self.device_key.clone()),
            card_hash: Some(self.card_hash.clone()),
            card: map_opt_ref(self.card.as_ref(), CapabilityCard::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::device_card_request(&wire)?;
        Ok(Self {
            device_key: req(wire.device_key, "DeviceCardRequest.device_key")?,
            card_hash: req(wire.card_hash, "DeviceCardRequest.card_hash")?,
            card: map_opt(wire.card, CapabilityCard::from_proto)?,
        })
    }
}

impl ProtoWire for DeviceCardAnswer {
    type Proto = p::DeviceCardAnswer;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::DeviceCardAnswer {
            send_card: Some(self.send_card),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::device_card_answer(&wire)?;
        Ok(Self {
            send_card: req(wire.send_card, "DeviceCardAnswer.send_card")?,
        })
    }
}

impl ProtoWire for DeviceSession {
    type Proto = p::DeviceSession;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        let class = match self.class {
            contract::client::DeviceClass::Unknown => p::DeviceClass::Unspecified as i32,
            known => device_class_out(known)?,
        };
        Ok(p::DeviceSession {
            id: Some(self.id.clone()),
            name: Some(self.name.clone()),
            class: Some(class),
            last_seen_ms: Some(self.last_seen_ms),
            current: Some(self.current),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::device_session(&wire)?;
        let raw_class = req(wire.class, "DeviceSession.class")?;
        let class = if raw_class == p::DeviceClass::Unspecified as i32 {
            contract::client::DeviceClass::Unknown
        } else {
            device_class_in(raw_class)?
        };
        Ok(Self {
            id: req(wire.id, "DeviceSession.id")?,
            name: req(wire.name, "DeviceSession.name")?,
            class,
            last_seen_ms: req(wire.last_seen_ms, "DeviceSession.last_seen_ms")?,
            current: req(wire.current, "DeviceSession.current")?,
        })
    }
}

impl ProtoWire for DeviceList {
    type Proto = p::DeviceList;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::DeviceList {
            devices: map_slice(&self.devices, DeviceSession::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::device_list(&wire)?;
        Ok(Self {
            devices: map_vec(wire.devices, DeviceSession::from_proto)?,
        })
    }
}

impl ProtoWire for Account {
    type Proto = p::Account;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Account {
            id: Some(self.id.clone()),
            email: Some(self.email.clone()),
            first_name: Some(self.first_name.clone()),
            last_name: Some(self.last_name.clone()),
            phone: self.phone.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::account(&wire)?;
        Ok(Self {
            id: req(wire.id, "Account.id")?,
            email: req(wire.email, "Account.email")?,
            first_name: req(wire.first_name, "Account.first_name")?,
            last_name: req(wire.last_name, "Account.last_name")?,
            phone: wire.phone,
        })
    }
}

impl ProtoWire for AccountUpdate {
    type Proto = p::AccountUpdate;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::AccountUpdate {
            first_name: self.first_name.clone(),
            last_name: self.last_name.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        Ok(Self {
            first_name: wire.first_name,
            last_name: wire.last_name,
        })
    }
}

impl ProtoWire for PasswordChange {
    type Proto = p::PasswordChange;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::PasswordChange {
            new_password: Some(self.new_password.clone()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::password_change(&wire)?;
        Ok(Self {
            new_password: req(wire.new_password, "PasswordChange.new_password")?,
        })
    }
}

impl ProtoWire for EmailChange {
    type Proto = p::EmailChange;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::EmailChange {
            email: Some(self.email.clone()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::email_change(&wire)?;
        Ok(Self {
            email: req(wire.email, "EmailChange.email")?,
        })
    }
}

impl ProtoWire for PhoneChange {
    type Proto = p::PhoneChange;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::PhoneChange {
            phone: Some(self.phone.clone()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::phone_change(&wire)?;
        Ok(Self {
            phone: req(wire.phone, "PhoneChange.phone")?,
        })
    }
}

impl ProtoWire for Consent {
    type Proto = p::Consent;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Consent {
            personal: Some(self.personal),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::consent(&wire)?;
        Ok(Self {
            personal: req(wire.personal, "Consent.personal")?,
        })
    }
}

impl ProtoWire for Profile {
    type Proto = p::Profile;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Profile {
            id: Some(self.id.clone()),
            name: Some(self.name.clone()),
            kids: Some(self.kids),
            main: Some(self.main),
            has_pin: Some(self.has_pin),
            avatar: self.avatar.clone(),
            language: self.language.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::profile(&wire)?;
        Ok(Self {
            id: req(wire.id, "Profile.id")?,
            name: req(wire.name, "Profile.name")?,
            kids: req(wire.kids, "Profile.kids")?,
            main: req(wire.main, "Profile.main")?,
            has_pin: req(wire.has_pin, "Profile.has_pin")?,
            avatar: wire.avatar,
            language: wire.language,
        })
    }
}

impl ProtoWire for ProfileList {
    type Proto = p::ProfileList;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::ProfileList {
            profiles: map_slice(&self.profiles, Profile::to_proto)?,
            active: self.active.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::profile_list(&wire)?;
        Ok(Self {
            profiles: map_vec(wire.profiles, Profile::from_proto)?,
            active: wire.active,
        })
    }
}

impl ProtoWire for ProfileCreate {
    type Proto = p::ProfileCreate;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::ProfileCreate {
            name: Some(self.name.clone()),
            kids: self.kids,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::profile_create(&wire)?;
        Ok(Self {
            name: req(wire.name, "ProfileCreate.name")?,
            kids: wire.kids,
        })
    }
}

impl ProtoWire for ProfileUpdate {
    type Proto = p::ProfileUpdate;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::ProfileUpdate {
            name: self.name.clone(),
            kids: self.kids,
            avatar: self.avatar.clone(),
            language: self.language.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        Ok(Self {
            name: wire.name,
            kids: wire.kids,
            avatar: wire.avatar,
            language: wire.language,
        })
    }
}

impl ProtoWire for AvatarPicture {
    type Proto = p::AvatarPicture;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::AvatarPicture {
            name: Some(self.name.clone()),
            path: Some(self.path.clone()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::avatar_picture(&wire)?;
        Ok(Self {
            name: req(wire.name, "AvatarPicture.name")?,
            path: req(wire.path, "AvatarPicture.path")?,
        })
    }
}

impl ProtoWire for AvatarSet {
    type Proto = p::AvatarSet;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::AvatarSet {
            name: Some(self.name.clone()),
            kids: Some(self.kids),
            pictures: map_slice(&self.pictures, AvatarPicture::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::avatar_set(&wire)?;
        Ok(Self {
            name: req(wire.name, "AvatarSet.name")?,
            kids: req(wire.kids, "AvatarSet.kids")?,
            pictures: map_vec(wire.pictures, AvatarPicture::from_proto)?,
        })
    }
}

impl ProtoWire for AvatarSets {
    type Proto = p::AvatarSets;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::AvatarSets {
            sets: map_slice(&self.sets, AvatarSet::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::avatar_sets(&wire)?;
        Ok(Self {
            sets: map_vec(wire.sets, AvatarSet::from_proto)?,
        })
    }
}

impl ProtoWire for ProfileEnter {
    type Proto = p::ProfileEnter;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::ProfileEnter {
            pin: self.pin.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        Ok(Self { pin: wire.pin })
    }
}

impl ProtoWire for ProfileEntered {
    type Proto = p::ProfileEntered;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::ProfileEntered {
            profile: Some(self.profile.to_proto()?),
            home: Some(screen_name_out(self.home)?),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::profile_entered(&wire)?;
        Ok(Self {
            profile: Profile::from_proto(req(wire.profile, "ProfileEntered.profile")?)?,
            home: screen_name_in(req(wire.home, "ProfileEntered.home")?)?,
        })
    }
}

impl ProtoWire for PinSet {
    type Proto = p::PinSet;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::PinSet {
            pin: self.pin.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        Ok(Self { pin: wire.pin })
    }
}

impl ProtoWire for ProfileTransfer {
    type Proto = p::ProfileTransfer;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::ProfileTransfer {
            to_account_email: Some(self.to_account_email.clone()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::profile_transfer(&wire)?;
        Ok(Self {
            to_account_email: req(wire.to_account_email, "ProfileTransfer.to_account_email")?,
        })
    }
}

impl ProtoWire for ProfileLimits {
    type Proto = p::ProfileLimits;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::ProfileLimits {
            age_rating: Some(self.age_rating.clone()),
            blocked_titles: self.blocked_titles.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::profile_limits(&wire)?;
        Ok(Self {
            age_rating: req(wire.age_rating, "ProfileLimits.age_rating")?,
            blocked_titles: wire.blocked_titles,
        })
    }
}

impl ProtoWire for ProfileSettings {
    type Proto = p::ProfileSettings;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::ProfileSettings {
            autoplay_next: Some(self.autoplay_next),
            autoplay_previews: Some(self.autoplay_previews),
            audio_language: self.audio_language.clone(),
            subtitle_language: self.subtitle_language.clone(),
            subtitle_style: self.subtitle_style.clone(),
            ui_language: self.ui_language.clone(),
            handle: self.handle.clone(),
            gender: self.gender.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::profile_settings(&wire)?;
        Ok(Self {
            autoplay_next: req(wire.autoplay_next, "ProfileSettings.autoplay_next")?,
            autoplay_previews: req(wire.autoplay_previews, "ProfileSettings.autoplay_previews")?,
            audio_language: wire.audio_language,
            subtitle_language: wire.subtitle_language,
            subtitle_style: wire.subtitle_style,
            ui_language: wire.ui_language,
            handle: wire.handle,
            gender: wire.gender,
        })
    }
}

impl ProtoWire for AccountExport {
    type Proto = p::AccountExport;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::AccountExport {
            account: Some(self.account.to_proto()?),
            profiles: map_slice(&self.profiles, Profile::to_proto)?,
            devices: map_slice(&self.devices, DeviceSession::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::account_export(&wire)?;
        Ok(Self {
            account: Account::from_proto(req(wire.account, "AccountExport.account")?)?,
            profiles: map_vec(wire.profiles, Profile::from_proto)?,
            devices: map_vec(wire.devices, DeviceSession::from_proto)?,
        })
    }
}
