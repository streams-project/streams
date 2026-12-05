// This file was changed for the Roku client (no generators: Hermes has none). See platform/tools/roku_wire.py.
// Copyright 2021-2024 Buf Technologies, Inc.
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//      http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.
/**
 * Iterate over all types - enumerations, extensions, services, messages -
 * and enumerations, extensions and messages nested in messages.
 */
// Not a generator: Hermes has none (decision 82, D5). The result is the same sequence, as an array.
export function nestedTypes(desc) {
    const out = [];
    switch (desc.kind) {
        case "file":
            for (const message of desc.messages) {
                out.push(message);
                for (const inner of nestedTypes(message)) out.push(inner);
            }
            for (const one of desc.enums) out.push(one);
            for (const one of desc.services) out.push(one);
            for (const one of desc.extensions) out.push(one);
            break;
        case "message":
            for (const message of desc.nestedMessages) {
                out.push(message);
                for (const inner of nestedTypes(message)) out.push(inner);
            }
            for (const one of desc.nestedEnums) out.push(one);
            for (const one of desc.nestedExtensions) out.push(one);
            break;
    }
    return out;
}
/**
 * Returns the ancestors of a given Protobuf element, up to the file.
 */
export function parentTypes(desc) {
    const parents = [];
    while (desc.kind !== "file") {
        const p = parent(desc);
        desc = p;
        parents.push(p);
    }
    return parents;
}
function parent(desc) {
    var _a;
    switch (desc.kind) {
        case "enum_value":
        case "field":
        case "oneof":
        case "rpc":
            return desc.parent;
        case "service":
            return desc.file;
        case "extension":
        case "enum":
        case "message":
            return (_a = desc.parent) !== null && _a !== void 0 ? _a : desc.file;
    }
}
