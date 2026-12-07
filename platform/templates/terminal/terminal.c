/* A host for the core in one C file: the starting point for a device with a C toolchain.
 * Speaks contract.v1 protobuf over the ABI 2 C bridge.
 */
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "core.h"

typedef struct { uint8_t *at; size_t len, cap; } Buf;
typedef struct { const uint8_t *at; size_t len; } Slice;
typedef struct { char *key; uint8_t *val; size_t val_len; } Pair;
typedef struct { Pair *pairs; size_t len; } Table; /* sorted by key */

typedef struct {
    CoreHandle *core;
    Table store, secrets;
    int has_store, has_secret, has_wake;
    uint64_t contract_ymd, wall_start, clock, mono_base, wake;
    char **lines;
    size_t line_count, next_script, next_answer;
} Host;

static void die(const char *form, ...) {
    va_list args;
    va_start(args, form);
    vfprintf(stderr, form, args);
    va_end(args);
    fputc('\n', stderr);
    exit(1);
}

static void *grown(void *block, size_t size) {
    void *moved = realloc(block, size ? size : 1);
    if (!moved) die("out of memory");
    return moved;
}

static void buf_push(Buf *buf, const void *bytes, size_t len) {
    if (len == 0) return;
    if (buf->len + len > buf->cap) {
        buf->cap = (buf->len + len) * 2 + 16;
        buf->at = grown(buf->at, buf->cap);
    }
    memcpy(buf->at + buf->len, bytes, len);
    buf->len += len;
}

static void buf_byte(Buf *buf, uint8_t b) { buf_push(buf, &b, 1); }

static void buf_varint(Buf *buf, uint64_t v) {
    while (v >= 0x80) {
        buf_byte(buf, (uint8_t)((v & 0x7f) | 0x80));
        v >>= 7;
    }
    buf_byte(buf, (uint8_t)v);
}

static void buf_tag(Buf *buf, uint32_t field, uint32_t wire) {
    buf_varint(buf, ((uint64_t)field << 3) | wire);
}

static void buf_ld(Buf *buf, uint32_t field, const uint8_t *bytes, size_t len) {
    buf_tag(buf, field, 2);
    buf_varint(buf, (uint64_t)len);
    buf_push(buf, bytes, len);
}

/* Hex helpers for the tape and transcript. */

static int hex_val(char c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

static void from_hex(const char *hex, Buf *out) {
    size_t i, n = strlen(hex);
    if (n % 2 != 0) die("odd hex length");
    for (i = 0; i < n; i += 2) {
        int hi = hex_val(hex[i]), lo = hex_val(hex[i + 1]);
        if (hi < 0 || lo < 0) die("bad hex byte");
        buf_byte(out, (uint8_t)((hi << 4) | lo));
    }
}

static void print_hex(const char *prefix, const uint8_t *bytes, size_t len) {
    static const char digits[] = "0123456789abcdef";
    size_t i;
    fputs(prefix, stdout);
    for (i = 0; i < len; i++) {
        putchar(digits[bytes[i] >> 4]);
        putchar(digits[bytes[i] & 0x0f]);
    }
    putchar('\n');
}

/* Minimal protobuf wire reader: enough to walk CoreOut and its Effect messages. */

static uint64_t read_varint(const uint8_t **at, const uint8_t *end) {
    uint64_t v = 0;
    unsigned shift = 0;
    while (*at < end) {
        uint8_t b = *(*at)++;
        if (shift >= 64) die("varint too long");
        v |= (uint64_t)(b & 0x7f) << shift;
        if ((b & 0x80) == 0) return v;
        shift += 7;
    }
    die("truncated varint");
    return 0;
}

static void skip_field(uint32_t wire, const uint8_t **at, const uint8_t *end) {
    uint64_t len;
    switch (wire) {
        case 0: (void)read_varint(at, end); break;
        case 1:
            if ((size_t)(end - *at) < 8) die("truncated fixed64");
            *at += 8;
            break;
        case 2:
            len = read_varint(at, end);
            if ((uint64_t)(end - *at) < len) die("truncated ld");
            *at += (size_t)len;
            break;
        case 5:
            if ((size_t)(end - *at) < 4) die("truncated fixed32");
            *at += 4;
            break;
        default: die("unknown wire type %u", wire);
    }
}

/* Sorted key -> binary value table. */

static char *copy_cstr(Slice s) {
    char *copy = grown(NULL, s.len + 1);
    if (s.len) memcpy(copy, s.at, s.len);
    copy[s.len] = '\0';
    return copy;
}

static int find(const Table *table, const char *key, size_t *place) {
    for (*place = 0; *place < table->len; (*place)++) {
        int order = strcmp(table->pairs[*place].key, key);
        if (order == 0) return 1;
        if (order > 0) break;
    }
    return 0;
}

static void table_put(Table *table, char *key, const uint8_t *val, size_t val_len) {
    size_t place;
    uint8_t *copy = grown(NULL, val_len);
    if (val_len) memcpy(copy, val, val_len);
    if (find(table, key, &place)) {
        free(key);
        free(table->pairs[place].val);
        table->pairs[place].val = copy;
        table->pairs[place].val_len = val_len;
        return;
    }
    table->pairs = grown(table->pairs, (table->len + 1) * sizeof(Pair));
    memmove(table->pairs + place + 1, table->pairs + place, (table->len - place) * sizeof(Pair));
    table->pairs[place].key = key;
    table->pairs[place].val = copy;
    table->pairs[place].val_len = val_len;
    table->len++;
}

static void table_remove(Table *table, const char *key) {
    size_t place;
    if (!find(table, key, &place)) return;
    free(table->pairs[place].key);
    free(table->pairs[place].val);
    table->len--;
    memmove(table->pairs + place, table->pairs + place + 1, (table->len - place) * sizeof(Pair));
}

/* Encoding a single Event into CoreIn's field-4 repeated buffer. */

static void push_event(Buf *events_field, const uint8_t *event_bytes, size_t len) {
    buf_ld(events_field, 4, event_bytes, len);
}

static void emit_unsupported(Buf *events_field, Slice id) {
    Buf ev = {0};
    if (id.len) buf_ld(&ev, 1, id.at, id.len);
    buf_ld(&ev, 7, NULL, 0);
    push_event(events_field, ev.at, ev.len);
    free(ev.at);
}

static void perform_table(Table *table, Slice id, uint32_t op, Slice key_slice, Slice val_slice,
                          uint32_t done_field, Buf *events_field) {
    char *key = copy_cstr(key_slice);
    Buf inner = {0}, ev = {0};
    size_t place;
    if (op == 1) { /* Get */
        if (find(table, key, &place)) {
            buf_ld(&inner, 1, table->pairs[place].val, table->pairs[place].val_len);
        }
    } else if (op == 2) { /* Put */
        table_put(table, copy_cstr(key_slice), val_slice.at, val_slice.len);
    } else if (op == 3) { /* Delete */
        table_remove(table, key);
    } else if (op == 4) { /* List (Store only) */
        size_t prefix_len = strlen(key);
        for (place = 0; place < table->len; place++) {
            const char *k = table->pairs[place].key;
            if (strncmp(k, key, prefix_len) != 0) continue;
            buf_ld(&inner, 2, (const uint8_t *)k, strlen(k));
        }
    }
    if (id.len) buf_ld(&ev, 1, id.at, id.len);
    buf_ld(&ev, done_field, inner.at, inner.len);
    push_event(events_field, ev.at, ev.len);
    free(inner.at);
    free(ev.at);
    free(key);
}

static const char *method_word(uint32_t method) {
    switch (method) {
        case 1: return "GET";
        case 2: return "POST";
        case 3: return "PUT";
        case 4: return "PATCH";
        case 5: return "DELETE";
        default: die("unknown http method %u", method); return "";
    }
}

static int quoted_eq(const char *tape_part, size_t tape_len, const uint8_t *want, size_t want_len) {
    return tape_len == want_len + 2 && tape_part[0] == '"' && tape_part[tape_len - 1] == '"' &&
           memcmp(tape_part + 1, want, want_len) == 0;
}

/* The next answer line: http, tab, "id", tab, "METHOD", tab, "path", tab, hex(Event). */
static void perform_http(Host *host, Slice id, Slice body, Buf *events_field) {
    const uint8_t *at = body.at, *end = body.at + body.len;
    uint32_t method = 0;
    Slice path = {NULL, 0};
    const char *line, *tab;
    const char *mword;
    Buf ev = {0};

    while (at < end) {
        uint64_t tag = read_varint(&at, end);
        uint32_t field = (uint32_t)(tag >> 3), wire = (uint32_t)(tag & 7);
        if (field == 1 && wire == 0) {
            method = (uint32_t)read_varint(&at, end);
        } else if (field == 2 && wire == 2) {
            uint64_t len = read_varint(&at, end);
            path.at = at;
            path.len = (size_t)len;
            at += path.len;
        } else {
            skip_field(wire, &at, end);
        }
    }

    while (host->next_answer < host->line_count &&
           strncmp(host->lines[host->next_answer], "http\t", 5) != 0) host->next_answer++;
    if (host->next_answer == host->line_count) die("no answer left on the tape");
    line = host->lines[host->next_answer++] + 5;

    tab = strchr(line, '\t');
    if (!tab || !quoted_eq(line, (size_t)(tab - line), id.at, id.len))
        die("the tape does not fit the core's id");
    line = tab + 1;

    mword = method_word(method);
    tab = strchr(line, '\t');
    if (!tab || !quoted_eq(line, (size_t)(tab - line), (const uint8_t *)mword, strlen(mword)))
        die("the tape does not fit the core's method");
    line = tab + 1;

    tab = strchr(line, '\t');
    if (!tab || !quoted_eq(line, (size_t)(tab - line), path.at, path.len))
        die("the tape does not fit the core's path");
    line = tab + 1;

    from_hex(line, &ev);
    push_event(events_field, ev.at, ev.len);
    free(ev.at);
}

static void parse_store_or_secret(Slice body, uint32_t *op, Slice *key, Slice *val) {
    const uint8_t *at = body.at, *end = body.at + body.len;
    *op = 0;
    key->at = NULL; key->len = 0;
    val->at = NULL; val->len = 0;
    while (at < end) {
        uint64_t tag = read_varint(&at, end);
        uint32_t field = (uint32_t)(tag >> 3), wire = (uint32_t)(tag & 7);
        if (field == 1 && wire == 0) {
            *op = (uint32_t)read_varint(&at, end);
        } else if (field == 2 && wire == 2) {
            uint64_t len = read_varint(&at, end);
            key->at = at; key->len = (size_t)len; at += key->len;
        } else if (field == 3 && wire == 2) {
            uint64_t len = read_varint(&at, end);
            val->at = at; val->len = (size_t)len; at += val->len;
        } else {
            skip_field(wire, &at, end);
        }
    }
}

static void perform_effect(Host *host, Slice effect, Buf *events_field) {
    const uint8_t *at = effect.at, *end = effect.at + effect.len;
    Slice id = {NULL, 0}, body = {NULL, 0};
    uint32_t kind = 0;
    while (at < end) {
        uint64_t tag = read_varint(&at, end);
        uint32_t field = (uint32_t)(tag >> 3), wire = (uint32_t)(tag & 7);
        if (field == 1 && wire == 2) {
            uint64_t len = read_varint(&at, end);
            id.at = at; id.len = (size_t)len; at += id.len;
        } else if (field >= 2 && field <= 9 && wire == 2) {
            uint64_t len = read_varint(&at, end);
            kind = field;
            body.at = at; body.len = (size_t)len; at += body.len;
        } else {
            skip_field(wire, &at, end);
        }
    }
    if (kind == 2) { /* Http */
        perform_http(host, id, body, events_field);
    } else if (kind == 3 && host->has_store) { /* Store */
        uint32_t op; Slice key, val;
        parse_store_or_secret(body, &op, &key, &val);
        perform_table(&host->store, id, op, key, val, 4, events_field);
    } else if (kind == 4 && host->has_secret) { /* Secret */
        uint32_t op; Slice name, val;
        parse_store_or_secret(body, &op, &name, &val);
        perform_table(&host->secrets, id, op, name, val, 5, events_field);
    } else if (kind >= 6 && kind <= 9) { /* Player, View, Open, Log */
        /* a real host acts on these */
    } else {
        emit_unsupported(events_field, id);
    }
}

static void step(Host *host, const uint8_t *first_events, size_t first_len) {
    Buf events = {0}, next_events = {0}, in = {0}, cdate = {0};
    buf_push(&events, first_events, first_len);
    for (;;) {
        uint8_t *out = NULL;
        size_t out_len = 0;
        const uint8_t *at, *end;
        int status;

        cdate.len = 0;
        buf_tag(&cdate, 1, 0);
        buf_varint(&cdate, host->contract_ymd);

        in.len = 0;
        buf_ld(&in, 1, cdate.at, cdate.len);
        buf_tag(&in, 2, 0);
        buf_varint(&in, host->wall_start + host->clock);
        buf_tag(&in, 3, 0);
        buf_varint(&in, host->clock - host->mono_base);
        buf_push(&in, events.at, events.len);

        print_hex("in ", in.at, in.len);
        status = core_step(host->core, in.at, in.len, &out, &out_len);
        if (status != CORE_OK) die("core_step gave %d", status);
        print_hex("out ", out, out_len);

        host->has_wake = 0;
        next_events.len = 0;
        at = out;
        end = out + out_len;
        while (at < end) {
            uint64_t tag = read_varint(&at, end);
            uint32_t field = (uint32_t)(tag >> 3), wire = (uint32_t)(tag & 7);
            if (field == 2 && wire == 2) {
                uint64_t len = read_varint(&at, end);
                Slice eff = {at, (size_t)len};
                at += eff.len;
                perform_effect(host, eff, &next_events);
            } else if (field == 4 && wire == 0) {
                host->has_wake = 1;
                host->wake = read_varint(&at, end);
            } else {
                skip_field(wire, &at, end);
            }
        }
        core_free(out, out_len);
        if (next_events.len == 0) break;
        events.len = 0;
        buf_push(&events, next_events.at, next_events.len);
    }
    if (host->has_wake && host->wake + host->mono_base <= host->clock) die("busy loop");
    free(events.at);
    free(next_events.at);
    free(in.at);
    free(cdate.at);
}

static void advance_to(Host *host, uint64_t at_ms) {
    while (host->has_wake && host->wake + host->mono_base <= at_ms) {
        host->clock = host->wake + host->mono_base;
        step(host, NULL, 0);
    }
    host->clock = at_ms;
}

static void open_core(Host *host, const char *line) {
    const char *hex = strchr(line, ' ') + 1;
    Buf cfg = {0};
    if (line[0] == '1') host->mono_base = host->clock;
    if (host->core) core_close(host->core);
    from_hex(hex, &cfg);
    host->core = core_open(cfg.at, cfg.len);
    if (!host->core) die("core_open refused config (%zu bytes)", cfg.len);
    host->has_wake = 0;
    print_hex("open ", cfg.at, cfg.len);
    free(cfg.at);
}

static void read_tape(Host *host, const char *path) {
    FILE *file = fopen(path, "rb");
    char *bytes, *line, *next;
    long size;
    if (!file) die("cannot read %s", path);
    fseek(file, 0, SEEK_END);
    size = ftell(file);
    rewind(file);
    bytes = grown(NULL, (size_t)size + 1);
    if (size > 0 && fread(bytes, 1, (size_t)size, file) != (size_t)size) die("cannot read %s", path);
    bytes[size] = '\0';
    fclose(file);
    for (line = bytes; *line; line = next) {
        char *nl = strchr(line, '\n');
        if (nl) {
            *nl = '\0';
            next = nl + 1;
        } else {
            next = line + strlen(line);
        }
        if (*line == '\0') continue;
        host->lines = grown(host->lines, (host->line_count + 1) * sizeof(char *));
        host->lines[host->line_count++] = line;
    }
}

int main(int argc, char **argv) {
    static Host host;
    if (argc != 2) die("usage: terminal session.tape");
    if (core_abi() != CORE_ABI) die("this host was built for ABI %d", CORE_ABI);
    read_tape(&host, argv[1]);
    for (; host.next_script < host.line_count; host.next_script++) {
        const char *line = host.lines[host.next_script];
        if (!strncmp(line, "contract ", 9)) {
            host.contract_ymd = strtoull(line + 9, NULL, 10);
        } else if (!strncmp(line, "wall ", 5)) {
            host.wall_start = strtoull(line + 5, NULL, 10);
        } else if (!strncmp(line, "device ", 7)) {
            host.has_store = line[7] == '1';
            host.has_secret = line[9] == '1';
        } else if (!strncmp(line, "open ", 5)) {
            open_core(&host, line + 5);
        } else if (!strncmp(line, "at ", 3)) {
            advance_to(&host, strtoull(line + 3, NULL, 10));
        } else if (!strcmp(line, "forget")) {
            while (host.secrets.len) table_remove(&host.secrets, host.secrets.pairs[0].key);
        } else if (!strncmp(line, "step", 4) && (line[4] == '\0' || line[4] == ' ')) {
            Buf evs = {0};
            if (line[4] == ' ' && line[5] != '\0') from_hex(line + 5, &evs);
            step(&host, evs.at, evs.len);
            free(evs.at);
        } else if (strncmp(line, "http\t", 5)) {
            die("unknown line: %s", line);
        }
    }
    if (host.core) core_close(host.core);
    return 0;
}
