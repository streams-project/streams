#include "core_wire_bridge.h"

#include <utility>

#include "../wire/proto_codec.h"
#include "../wire/proto_reader.h"

namespace streams::app {
namespace {

using streams::wire::Node;

template <class T> std::optional<T> tryRead(const char *msg_name, const std::string &bytes) {
    try {
        return streams::wire::read<T>(msg_name, bytes);
    } catch (...) {
        return std::nullopt;
    }
}

Node buildEpisodeRef(std::int64_t season, std::int64_t episode) {
    Node ep = Node::makeMessage();
    ep.put("season", Node::makeVarint(static_cast<std::uint64_t>(season)));
    ep.put("episode", Node::makeVarint(static_cast<std::uint64_t>(episode)));
    return ep;
}

Node buildCommand(const CoreCommandMsg &cmd) {
    Node c = Node::makeMessage();
    switch (cmd.kind) {
    case CoreCommandMsg::Kind::List: {
        Node arm = Node::makeMessage();
        arm.put("title", Node::makeText(cmd.title));
        arm.put("in_list", Node::makeBool(cmd.flag));
        c.put("list", std::move(arm));
        break;
    }
    case CoreCommandMsg::Kind::Rate: {
        Node arm = Node::makeMessage();
        arm.put("title", Node::makeText(cmd.title));
        if (cmd.rating.has_value()) {
            arm.put("rating", Node::makeText(*cmd.rating));
        }
        c.put("rate", std::move(arm));
        break;
    }
    case CoreCommandMsg::Kind::Hide: {
        Node arm = Node::makeMessage();
        arm.put("title", Node::makeText(cmd.title));
        c.put("hide", std::move(arm));
        break;
    }
    case CoreCommandMsg::Kind::ClearHistory:
        c.put("clear_history", Node::makeMessage());
        break;
    case CoreCommandMsg::Kind::Setting: {
        Node arm = Node::makeMessage();
        arm.put("key", Node::makeText(cmd.setting_key));
        arm.put("value", Node::makeText(cmd.setting_value));
        c.put("setting", std::move(arm));
        break;
    }
    case CoreCommandMsg::Kind::Remind: {
        Node arm = Node::makeMessage();
        arm.put("title", Node::makeText(cmd.title));
        arm.put("on", Node::makeBool(cmd.flag));
        c.put("remind", std::move(arm));
        break;
    }
    }
    return c;
}

Node buildAction(const CoreActionMsg &a) {
    Node out = Node::makeMessage();
    switch (a.kind) {
    case CoreActionMsg::Kind::SignIn: {
        Node arm = Node::makeMessage();
        arm.put("email", Node::makeText(a.email));
        arm.put("password", Node::makeText(a.password));
        out.put("sign_in", std::move(arm));
        break;
    }
    case CoreActionMsg::Kind::DeviceSignIn: {
        Node arm = Node::makeMessage();
        arm.put("device_name", Node::makeText(a.device_name));
        out.put("device_sign_in", std::move(arm));
        break;
    }
    case CoreActionMsg::Kind::DeviceSignInStop:
        out.put("device_sign_in_stop", Node::makeMessage());
        break;
    case CoreActionMsg::Kind::SignOut: {
        Node arm = Node::makeMessage();
        arm.put("everywhere", Node::makeBool(a.everywhere));
        out.put("sign_out", std::move(arm));
        break;
    }
    case CoreActionMsg::Kind::EnterProfile: {
        Node arm = Node::makeMessage();
        arm.put("profile", Node::makeText(a.profile));
        if (a.pin.has_value()) {
            arm.put("pin", Node::makeText(*a.pin));
        }
        out.put("enter_profile", std::move(arm));
        break;
    }
    case CoreActionMsg::Kind::Play: {
        Node arm = Node::makeMessage();
        arm.put("title", Node::makeText(a.title));
        if (a.has_episode) {
            arm.put("episode", buildEpisodeRef(a.season, a.episode));
        }
        out.put("play", std::move(arm));
        break;
    }
    case CoreActionMsg::Kind::Pause:
        out.put("pause", Node::makeMessage());
        break;
    case CoreActionMsg::Kind::Unpause:
        out.put("unpause", Node::makeMessage());
        break;
    case CoreActionMsg::Kind::Seek: {
        Node arm = Node::makeMessage();
        arm.put("to_ms", Node::makeVarint(a.to_ms));
        out.put("seek", std::move(arm));
        break;
    }
    case CoreActionMsg::Kind::SelectAudio: {
        Node arm = Node::makeMessage();
        arm.put("track", Node::makeText(a.track.value_or(std::string())));
        out.put("select_audio", std::move(arm));
        break;
    }
    case CoreActionMsg::Kind::SelectText: {
        Node arm = Node::makeMessage();
        if (a.track.has_value()) {
            arm.put("track", Node::makeText(*a.track));
        }
        out.put("select_text", std::move(arm));
        break;
    }
    case CoreActionMsg::Kind::NextSubtitleFile:
        out.put("next_subtitle_file", Node::makeMessage());
        break;
    case CoreActionMsg::Kind::SetRate: {
        Node arm = Node::makeMessage();
        arm.put("percent", Node::makeVarint(a.rate_percent));
        out.put("set_rate", std::move(arm));
        break;
    }
    case CoreActionMsg::Kind::Stop:
        out.put("stop", Node::makeMessage());
        break;
    case CoreActionMsg::Kind::Command: {
        Node arm = Node::makeMessage();
        arm.put("command", buildCommand(a.command));
        out.put("command", std::move(arm));
        break;
    }
    case CoreActionMsg::Kind::Request: {
        Node arm = Node::makeMessage();
        arm.put("method", Node::makeText(a.req_method));
        arm.put("path", Node::makeText(a.req_path));
        if (a.req_body.has_value()) {
            arm.put("body", Node::makeBytes(*a.req_body));
        }
        out.put("request", std::move(arm));
        break;
    }
    }
    return out;
}

Node buildTrack(const streams::watch::Track &t) {
    Node out = Node::makeMessage();
    out.put("id", Node::makeText(t.id));
    if (!t.lang.empty()) out.put("lang", Node::makeText(t.lang));
    if (!t.label.empty()) out.put("label", Node::makeText(t.label));
    if (t.selected) out.put("selected", Node::makeBool(true));
    return out;
}

Node buildDriverEvent(const PlayerEvent &pe) {
    Node out = Node::makeMessage();
    switch (pe.kind) {
    case PlayerEvent::Kind::FirstFrame:
        out.put("first_frame", Node::makeMessage());
        break;
    case PlayerEvent::Kind::Position: {
        Node arm = Node::makeMessage();
        arm.put("time_ms", Node::makeVarint(pe.time_ms));
        if (pe.has_duration) arm.put("duration_ms", Node::makeVarint(pe.duration_ms));
        if (pe.has_video_width) arm.put("video_width", Node::makeVarint(pe.video_width));
        if (pe.has_picture) arm.put("has_picture", Node::makeBool(pe.picture));
        out.put("position", std::move(arm));
        break;
    }
    case PlayerEvent::Kind::Stalled:
        out.put("stalled", Node::makeMessage());
        break;
    case PlayerEvent::Kind::Ended:
        out.put("ended", Node::makeMessage());
        break;
    case PlayerEvent::Kind::Tracks: {
        Node arm = Node::makeMessage();
        Node audio = Node::makeArray();
        for (const auto &t : pe.audio) audio.items.push_back(buildTrack(t));
        Node text = Node::makeArray();
        for (const auto &t : pe.text) text.items.push_back(buildTrack(t));
        arm.put("audio", std::move(audio));
        arm.put("text", std::move(text));
        out.put("tracks", std::move(arm));
        break;
    }
    case PlayerEvent::Kind::Error: {
        Node arm = Node::makeMessage();
        arm.put("class", Node::makeText(pe.error_class.empty() ? "network" : pe.error_class));
        out.put("error", std::move(arm));
        break;
    }
    }
    return out;
}

Node buildEvent(const CoreEventMsg &ev) {
    Node out = Node::makeMessage();
    if (!ev.id.empty()) {
        out.put("id", Node::makeText(ev.id));
    }
    switch (ev.kind) {
    case CoreEventMsg::Kind::HttpDone: {
        Node arm = Node::makeMessage();
        arm.put("status", Node::makeVarint(ev.status));
        if (!ev.headers.empty()) {
            arm.put("headers", Node::makeMap(ev.headers));
        }
        if (ev.body.has_value()) {
            arm.put("body", Node::makeBytes(*ev.body));
        }
        out.put("http_done", std::move(arm));
        break;
    }
    case CoreEventMsg::Kind::HttpFailed: {
        Node arm = Node::makeMessage();
        arm.put("reason", Node::makeText(ev.fail_reason.empty() ? "offline" : ev.fail_reason));
        out.put("http_failed", std::move(arm));
        break;
    }
    case CoreEventMsg::Kind::StoreDone: {
        Node arm = Node::makeMessage();
        if (ev.bytes_value.has_value()) {
            arm.put("value", Node::makeBytes(*ev.bytes_value));
        }
        if (!ev.keys.empty()) {
            Node arr = Node::makeArray();
            for (const auto &k : ev.keys) arr.items.push_back(Node::makeText(k));
            arm.put("keys", std::move(arr));
        }
        out.put("store_done", std::move(arm));
        break;
    }
    case CoreEventMsg::Kind::SecretDone: {
        Node arm = Node::makeMessage();
        if (ev.bytes_value.has_value()) {
            arm.put("value", Node::makeBytes(*ev.bytes_value));
        }
        out.put("secret_done", std::move(arm));
        break;
    }
    case CoreEventMsg::Kind::TimerFired:
        out.put("timer_fired", Node::makeMessage());
        break;
    case CoreEventMsg::Kind::Unsupported:
        out.put("unsupported", Node::makeMessage());
        break;
    case CoreEventMsg::Kind::Cancelled:
        out.put("cancelled", Node::makeMessage());
        break;
    case CoreEventMsg::Kind::Visibility: {
        Node arm = Node::makeMessage();
        arm.put("visible", Node::makeBool(ev.flag));
        out.put("visibility", std::move(arm));
        break;
    }
    case CoreEventMsg::Kind::Network: {
        Node arm = Node::makeMessage();
        arm.put("online", Node::makeBool(ev.flag));
        out.put("network", std::move(arm));
        break;
    }
    case CoreEventMsg::Kind::Activity:
        out.put("activity", Node::makeMessage());
        break;
    case CoreEventMsg::Kind::Address: {
        Node arm = Node::makeMessage();
        arm.put("address", Node::makeText(ev.address));
        out.put("address", std::move(arm));
        break;
    }
    case CoreEventMsg::Kind::Action: {
        Node arm = Node::makeMessage();
        arm.put("action", buildAction(ev.action));
        out.put("action", std::move(arm));
        break;
    }
    case CoreEventMsg::Kind::Driver: {
        Node arm = Node::makeMessage();
        arm.put("generation", Node::makeVarint(ev.driver_generation));
        arm.put("event", buildDriverEvent(ev.driver_event));
        out.put("driver", std::move(arm));
        break;
    }
    }
    return out;
}

PlayerOp parseDriverCommand(const Node &cmd) {
    PlayerOp op;
    if (const Node *open = cmd.find("open")) {
        op.kind = PlayerOp::Kind::Open;
        op.url = open->str("url");
        op.headers = open->strMap("headers");
        op.start_at_ms = open->u64("start_at_ms");
        op.generation = static_cast<std::uint32_t>(open->u64("generation"));
        op.max_height = static_cast<std::uint32_t>(open->u64("max_height"));
        op.max_bitrate = static_cast<std::uint32_t>(open->u64("max_bitrate"));
    } else if (cmd.find("play")) {
        op.kind = PlayerOp::Kind::Play;
    } else if (cmd.find("pause")) {
        op.kind = PlayerOp::Kind::Pause;
    } else if (const Node *seek = cmd.find("seek")) {
        op.kind = PlayerOp::Kind::Seek;
        op.to_ms = seek->u64("to_ms");
    } else if (const Node *rate = cmd.find("rate")) {
        op.kind = PlayerOp::Kind::Rate;
        op.percent = static_cast<std::uint32_t>(rate->u64("percent", 100));
    } else if (const Node *vol = cmd.find("volume")) {
        op.kind = PlayerOp::Kind::Volume;
        op.percent = static_cast<std::uint32_t>(vol->u64("percent", 100));
    } else if (const Node *sa = cmd.find("select_audio")) {
        op.kind = PlayerOp::Kind::SelectAudio;
        op.track = sa->str("track");
    } else if (const Node *st = cmd.find("select_text")) {
        op.kind = PlayerOp::Kind::SelectText;
        op.track = st->optStr("track");
    } else {
        op.kind = PlayerOp::Kind::Close;
    }
    return op;
}

CoreEffect parseEffect(const Node &eff) {
    CoreEffect out;
    out.id = eff.str("id");
    if (const Node *h = eff.find("http")) {
        out.kind = CoreEffect::Kind::Http;
        out.http.id = out.id;
        out.http.method = h->str("method");
        out.http.path = h->str("path");
        out.http.headers = h->strMap("headers");
        out.http.body = h->str("body");
        out.http.deadline_ms = static_cast<std::uint32_t>(h->u64("deadline_ms", 15000));
        out.http.to_screen = (h->str("to") == "screen");
    } else if (const Node *s = eff.find("store")) {
        out.kind = CoreEffect::Kind::Store;
        out.store.id = out.id;
        const std::string op = s->str("op");
        if (op == "put") out.store.kind = StoreOp::Kind::Put;
        else if (op == "delete") out.store.kind = StoreOp::Kind::Delete;
        else if (op == "list") out.store.kind = StoreOp::Kind::List;
        else out.store.kind = StoreOp::Kind::Get;
        out.store.key = s->str("key");
        out.store.value = s->str("value");
    } else if (const Node *sec = eff.find("secret")) {
        out.kind = CoreEffect::Kind::Secret;
        out.secret.id = out.id;
        const std::string op = sec->str("op");
        if (op == "put") out.secret.kind = SecretOp::Kind::Put;
        else if (op == "delete") out.secret.kind = SecretOp::Kind::Delete;
        else out.secret.kind = SecretOp::Kind::Get;
        out.secret.name = sec->str("name");
        out.secret.value = sec->str("value");
    } else if (const Node *t = eff.find("timer")) {
        out.kind = CoreEffect::Kind::Timer;
        out.timer_cancel = (t->str("op") == "clear");
        out.timer_after_ms = t->u64("after_ms");
    } else if (const Node *p = eff.find("player")) {
        out.kind = CoreEffect::Kind::Player;
        if (const Node *cmd = p->find("command")) {
            out.player = parseDriverCommand(*cmd);
        }
    } else if (const Node *ve = eff.find("view")) {
        if (const Node *n = ve->find("notice")) {
            out.kind = CoreEffect::Kind::ViewNotice;
            out.notice_label = n->str("label");
            out.notice_text = n->str("text");
        } else if (const Node *b = ve->find("body")) {
            out.kind = CoreEffect::Kind::ViewBody;
            out.body_request_id = b->str("request");
            out.body_bytes = b->str("body");
            out.body_stale = b->flag("stale");
        }
    } else if (eff.find("open")) {
        out.kind = CoreEffect::Kind::Open;
    } else if (eff.find("log")) {
        out.kind = CoreEffect::Kind::Log;
    } else if (eff.find("transfer")) {
        out.kind = CoreEffect::Kind::Transfer;
    } else {
        out.kind = CoreEffect::Kind::Unknown;
    }
    return out;
}

CoreView parseView(const Node &v) {
    CoreView out;
    if (const Node *s = v.find("session")) {
        CoreSession cs;
        cs.state = s->str("state");
        cs.user_id = s->str("user_id");
        cs.email = s->str("email");
        cs.expires_at_ms = s->u64("expires_at_ms");
        cs.profile = s->optStr("profile");
        cs.scope = s->optStr("scope");
        cs.ended = s->optStr("ended");
        out.session = std::move(cs);
    }
    if (const Node *d = v.find("device_sign_in")) {
        CoreDeviceSignIn ds;
        ds.state = d->str("state");
        ds.user_code = d->str("user_code");
        ds.verification_uri = d->str("verification_uri");
        ds.verification_uri_complete = d->str("verification_uri_complete");
        ds.expires_in = static_cast<std::uint32_t>(d->u64("expires_in"));
        out.device_sign_in = std::move(ds);
    }
    if (const Node *r = v.find("route")) {
        CoreRoute cr;
        cr.target = r->str("target");
        cr.screen = r->optStr("screen");
        cr.genre = r->optStr("genre");
        cr.title = r->optStr("title");
        if (const Node *ep = r->find("episode")) {
            cr.has_episode = true;
            cr.season = static_cast<std::int64_t>(ep->u64("season"));
            cr.episode = static_cast<std::int64_t>(ep->u64("episode"));
        }
        cr.next = r->optStr("next");
        cr.code = r->optStr("code");
        out.route = std::move(cr);
    }
    if (const Node *g = v.find("gate")) {
        out.gate_ask = g->flag("ask");
    }
    if (const Node *p = v.find("play")) {
        out.play = tryRead<contract::PlayView>("contract.v1.PlayView", p->raw_bytes);
    }
    if (const Node *pl = v.find("profiles")) {
        if (auto list = tryRead<contract::ProfileList>("contract.v1.ProfileList", pl->raw_bytes)) {
            out.profiles = std::move(list->profiles);
        }
    }
    if (const Node *h = v.find("hello")) {
        out.hello = tryRead<contract::Hello>("contract.v1.Hello", h->raw_bytes);
    }
    return out;
}

} // namespace

bool CoreWireBridge::open(const CoreConfigMsg &config) {
    if (streams::Core::abi() != CORE_ABI) {
        return false;
    }
    try {
        Node n = Node::makeMessage();
        n.put("contract", Node::makeText(config.contract_date));
        n.put("class", Node::makeText(config.device_class));
        n.put("form", Node::makeText(config.form));
        n.put("mode", Node::makeText(config.mode));
        n.put("app", Node::makeText(config.app));
        n.put("version", Node::makeText(config.version));
        n.put("os", Node::makeText(config.os));
        n.put("seed", Node::makeText(config.seed));
        const std::string bytes = streams::wire::encode("contract.v1.CoreConfig", n);
        return core_.open(bytes);
    } catch (...) {
        return false;
    }
}

std::optional<CoreOutMsg> CoreWireBridge::step(const CoreInMsg &in) {
    if (!core_.isOpen()) return std::nullopt;
    try {
        Node n = Node::makeMessage();
        n.put("contract", Node::makeText(in.contract_date));
        n.put("now_ms", Node::makeVarint(in.now_ms));
        n.put("mono_ms", Node::makeVarint(in.mono_ms));
        if (!in.events.empty()) {
            Node arr = Node::makeArray();
            arr.items.reserve(in.events.size());
            for (const auto &ev : in.events) {
                arr.items.push_back(buildEvent(ev));
            }
            n.put("events", std::move(arr));
        }
        const std::string in_bytes = streams::wire::encode("contract.v1.CoreIn", n);
        const streams::Stepped stepped = core_.step(in_bytes);
        if (stepped.status != streams::Status::Ok) {
            return std::nullopt;
        }
        const Node decoded = streams::wire::decode("contract.v1.CoreOut", stepped.out);
        CoreOutMsg out;
        if (const Node *effs = decoded.find("effects")) {
            out.effects.reserve(effs->items.size());
            for (const auto &item : effs->items) {
                out.effects.push_back(parseEffect(item));
            }
        }
        if (const Node *v = decoded.find("view")) {
            out.view = parseView(*v);
        }
        out.next_wake_ms = decoded.optU64("next_wake_ms");
        return out;
    } catch (...) {
        return std::nullopt;
    }
}

void CoreWireBridge::close() { core_.close(); }

// ------------------------------------------------------------------------------- REST Encoders

std::string CoreWireBridge::encodeNotificationRead(const std::string &up_to) {
    Node n = Node::makeMessage();
    n.put("up_to", Node::makeText(up_to));
    return streams::wire::encode("contract.v1.NotificationRead", n);
}

std::string CoreWireBridge::encodeProfileCreate(const std::string &name, bool kids) {
    Node n = Node::makeMessage();
    n.put("name", Node::makeText(name));
    if (kids) n.put("kids", Node::makeBool(true));
    return streams::wire::encode("contract.v1.ProfileCreate", n);
}

std::string CoreWireBridge::encodeProfileUpdate(
    const streams::gate::EditProfile::ProfilePatch &patch) {
    Node n = Node::makeMessage();
    if (patch.has_name) n.put("name", Node::makeText(patch.name));
    if (patch.has_avatar) n.put("avatar", Node::makeText(patch.avatar));
    if (patch.has_language) n.put("language", Node::makeText(patch.language));
    return streams::wire::encode("contract.v1.ProfileUpdate", n);
}

std::string CoreWireBridge::encodePinSet(const std::optional<std::string> &pin) {
    Node n = Node::makeMessage();
    if (pin.has_value()) n.put("pin", Node::makeText(*pin));
    return streams::wire::encode("contract.v1.PinSet", n);
}

std::string CoreWireBridge::encodeProfileEnter(const std::string &pin) {
    Node n = Node::makeMessage();
    if (!pin.empty()) n.put("pin", Node::makeText(pin));
    return streams::wire::encode("contract.v1.ProfileEnter", n);
}

std::string CoreWireBridge::encodeConfirm(const std::string &password) {
    Node n = Node::makeMessage();
    if (!password.empty()) n.put("password", Node::makeText(password));
    return streams::wire::encode("contract.v1.Confirm", n);
}

std::string CoreWireBridge::encodeReport(const std::string &code, const std::string &build,
                                         const std::optional<std::string> &detail) {
    Node n = Node::makeMessage();
    n.put("code", Node::makeText(code));
    n.put("build", Node::makeText(build));
    if (detail.has_value() && !detail->empty()) {
        n.put("detail", Node::makeText(*detail));
    }
    return streams::wire::encode("contract.v1.Report", n);
}

// ------------------------------------------------------------------------------- REST Decoders

std::optional<contract::Screen> CoreWireBridge::decodeScreen(const std::string &bytes) {
    return tryRead<contract::Screen>("contract.v1.Screen", bytes);
}
std::optional<contract::Nav> CoreWireBridge::decodeNav(const std::string &bytes) {
    return tryRead<contract::Nav>("contract.v1.Nav", bytes);
}
std::optional<contract::TitleDetail> CoreWireBridge::decodeTitleDetail(const std::string &bytes) {
    return tryRead<contract::TitleDetail>("contract.v1.TitleDetail", bytes);
}
std::optional<contract::Season> CoreWireBridge::decodeSeason(const std::string &bytes) {
    return tryRead<contract::Season>("contract.v1.Season", bytes);
}
std::optional<contract::More> CoreWireBridge::decodeMore(const std::string &bytes) {
    return tryRead<contract::More>("contract.v1.More", bytes);
}
std::optional<contract::Strings> CoreWireBridge::decodeStrings(const std::string &bytes) {
    return tryRead<contract::Strings>("contract.v1.Strings", bytes);
}
std::optional<contract::Hello> CoreWireBridge::decodeHello(const std::string &bytes) {
    return tryRead<contract::Hello>("contract.v1.Hello", bytes);
}
std::optional<contract::ProfileList> CoreWireBridge::decodeProfileList(const std::string &bytes) {
    return tryRead<contract::ProfileList>("contract.v1.ProfileList", bytes);
}
std::optional<contract::Profile> CoreWireBridge::decodeProfile(const std::string &bytes) {
    return tryRead<contract::Profile>("contract.v1.Profile", bytes);
}
std::optional<contract::ProfileGate> CoreWireBridge::decodeProfileGate(const std::string &bytes) {
    return tryRead<contract::ProfileGate>("contract.v1.ProfileGate", bytes);
}
std::optional<contract::ProfileSettings> CoreWireBridge::decodeProfileSettings(
    const std::string &bytes) {
    return tryRead<contract::ProfileSettings>("contract.v1.ProfileSettings", bytes);
}
std::optional<contract::ProfileLimits> CoreWireBridge::decodeProfileLimits(
    const std::string &bytes) {
    return tryRead<contract::ProfileLimits>("contract.v1.ProfileLimits", bytes);
}
std::optional<contract::AvatarSets> CoreWireBridge::decodeAvatarSets(const std::string &bytes) {
    return tryRead<contract::AvatarSets>("contract.v1.AvatarSets", bytes);
}
std::optional<contract::LanguageList> CoreWireBridge::decodeLanguageList(const std::string &bytes) {
    return tryRead<contract::LanguageList>("contract.v1.LanguageList", bytes);
}
std::optional<contract::DeviceList> CoreWireBridge::decodeDeviceList(const std::string &bytes) {
    return tryRead<contract::DeviceList>("contract.v1.DeviceList", bytes);
}
std::optional<contract::Account> CoreWireBridge::decodeAccount(const std::string &bytes) {
    return tryRead<contract::Account>("contract.v1.Account", bytes);
}
std::optional<contract::Notifications> CoreWireBridge::decodeNotifications(
    const std::string &bytes) {
    return tryRead<contract::Notifications>("contract.v1.Notifications", bytes);
}
std::optional<contract::NotificationCount> CoreWireBridge::decodeNotificationCount(
    const std::string &bytes) {
    return tryRead<contract::NotificationCount>("contract.v1.NotificationCount", bytes);
}
std::optional<contract::Suggestions> CoreWireBridge::decodeSuggestions(const std::string &bytes) {
    return tryRead<contract::Suggestions>("contract.v1.Suggestions", bytes);
}
std::optional<contract::PublicTitles> CoreWireBridge::decodePublicTitles(const std::string &bytes) {
    return tryRead<contract::PublicTitles>("contract.v1.PublicTitles", bytes);
}
std::optional<contract::HelpHome> CoreWireBridge::decodeHelpHome(const std::string &bytes) {
    return tryRead<contract::HelpHome>("contract.v1.HelpHome", bytes);
}
std::optional<contract::HelpArticle> CoreWireBridge::decodeHelpArticle(const std::string &bytes) {
    return tryRead<contract::HelpArticle>("contract.v1.HelpArticle", bytes);
}
std::optional<contract::HelpPolicy> CoreWireBridge::decodeHelpPolicy(const std::string &bytes) {
    return tryRead<contract::HelpPolicy>("contract.v1.HelpPolicy", bytes);
}
std::optional<contract::SubtitleBody> CoreWireBridge::decodeSubtitleBody(const std::string &bytes) {
    return tryRead<contract::SubtitleBody>("contract.v1.SubtitleBody", bytes);
}

} // namespace streams::app
