// Real protobuf-backed `ICoreBridge` connecting `streams::app::App` to `streams::Core`
// (`libbridge_c.a`) through `apps/xbox/wire/` (`proto_codec` + `proto_reader`).
//
// Zero hand-numbered protobuf fields: every message is encoded and decoded through the generated
// schema tables in `apps/xbox/wire/proto_tables.hpp`.
#ifndef STREAMS_XBOX_APP_CORE_WIRE_BRIDGE_H
#define STREAMS_XBOX_APP_CORE_WIRE_BRIDGE_H

#include "../host/core_host.h"
#include "protocol.h"

namespace streams::app {

class CoreWireBridge : public ICoreBridge {
public:
    CoreWireBridge() = default;
    ~CoreWireBridge() override { close(); }

    bool open(const CoreConfigMsg &config) override;
    std::optional<CoreOutMsg> step(const CoreInMsg &in) override;
    void close() override;

    // REST write encoders (`application/x-protobuf` via `proto_tables.hpp`).
    std::string encodeNotificationRead(const std::string &up_to) override;
    std::string encodeProfileCreate(const std::string &name, bool kids) override;
    std::string encodeProfileUpdate(const streams::gate::EditProfile::ProfilePatch &patch) override;
    std::string encodePinSet(const std::optional<std::string> &pin) override;
    std::string encodeProfileEnter(const std::string &pin) override;
    std::string encodeConfirm(const std::string &password) override;
    std::string encodeReport(const std::string &code, const std::string &build,
                             const std::optional<std::string> &detail) override;

    // REST response decoders (`application/x-protobuf` -> `Contract.hpp` via `proto_reader`).
    std::optional<contract::Screen> decodeScreen(const std::string &bytes) override;
    std::optional<contract::Nav> decodeNav(const std::string &bytes) override;
    std::optional<contract::TitleDetail> decodeTitleDetail(const std::string &bytes) override;
    std::optional<contract::Season> decodeSeason(const std::string &bytes) override;
    std::optional<contract::More> decodeMore(const std::string &bytes) override;
    std::optional<contract::Strings> decodeStrings(const std::string &bytes) override;
    std::optional<contract::Hello> decodeHello(const std::string &bytes) override;
    std::optional<contract::ProfileList> decodeProfileList(const std::string &bytes) override;
    std::optional<contract::Profile> decodeProfile(const std::string &bytes) override;
    std::optional<contract::ProfileGate> decodeProfileGate(const std::string &bytes) override;
    std::optional<contract::ProfileSettings> decodeProfileSettings(const std::string &bytes) override;
    std::optional<contract::ProfileLimits> decodeProfileLimits(const std::string &bytes) override;
    std::optional<contract::AvatarSets> decodeAvatarSets(const std::string &bytes) override;
    std::optional<contract::LanguageList> decodeLanguageList(const std::string &bytes) override;
    std::optional<contract::DeviceList> decodeDeviceList(const std::string &bytes) override;
    std::optional<contract::Account> decodeAccount(const std::string &bytes) override;
    std::optional<contract::Notifications> decodeNotifications(const std::string &bytes) override;
    std::optional<contract::NotificationCount> decodeNotificationCount(
        const std::string &bytes) override;
    std::optional<contract::Suggestions> decodeSuggestions(const std::string &bytes) override;
    std::optional<contract::PublicTitles> decodePublicTitles(const std::string &bytes) override;
    std::optional<contract::HelpHome> decodeHelpHome(const std::string &bytes) override;
    std::optional<contract::HelpArticle> decodeHelpArticle(const std::string &bytes) override;
    std::optional<contract::HelpPolicy> decodeHelpPolicy(const std::string &bytes) override;
    std::optional<contract::SubtitleBody> decodeSubtitleBody(const std::string &bytes) override;

private:
    streams::Core core_;
};

} // namespace streams::app

#endif // STREAMS_XBOX_APP_CORE_WIRE_BRIDGE_H
