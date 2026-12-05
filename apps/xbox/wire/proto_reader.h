// Protobuf bytes into the tree `Contract.hpp` reads (decision 88, D6c).
//
// The server answers `application/x-protobuf`. This surface's code reads the contract through
// `contract::T::read(Json::Value)`, so the one place bytes become that tree is here, driven by the
// schema's own table (`proto_tables.hpp`, written by `platform/tools/xbox_wire.py`). The surfaces
// keep the types they were written against, the way Roku does through `apps/roku/src/decode.ts`,
// and the reader is held the same way: `proto_reader_test.cpp` reads every `.pb` fixture Rust
// writes and must get the JSON fixture it came from.
//
// What is not generic is named in `proto_reader.cpp`: a title key and a day are text here and
// messages on the wire; a scalar with no presence arrives as its default, never as absent; a rule
// the schema states as a field option (`required`, `presence_lost`) comes from the table; and a
// message holding a `oneof` or a `bytes` field is refused as `Unsupported` rather than guessed at.
#ifndef STREAMS_XBOX_PROTO_READER_H
#define STREAMS_XBOX_PROTO_READER_H

#include <stdexcept>
#include <string>

#include "Contract.hpp"

namespace streams::wire {

// A message this reader does not carry: it holds a `oneof` or a `bytes` field, or is unknown.
class Unsupported : public std::runtime_error {
public:
    explicit Unsupported(const std::string &why) : std::runtime_error(why) {}
};

// `bytes` as the message `name` ("contract.v1.Screen"), as the JSON tree the contract reads. Throws
// `contract::Refused` for an answer that breaks a rule (a required field missing, a day that is
// not one) and `Unsupported` for a message this reader does not carry.
contract::Json::Value to_json(const std::string &name, const std::string &bytes);

// `bytes` as a `T`, which is the one line a surface needs: `read<contract::Screen>(...)`.
template <class T> T read(const std::string &name, const std::string &bytes) {
    return T::read(to_json(name, bytes));
}

} // namespace streams::wire

#endif
