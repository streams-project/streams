//! TypeScript types.

use std::fmt::Write;

use contract::version::{ABI_VERSION, WIRE_VERSION};

use crate::shape::{Field, Item, Shape, Ty};

/// Checked text as a template type, so a bare id is a compile error. Patterns have no other
/// form here, and a checked name with no template stays plain text.
fn template(name: &str) -> &'static str {
    match name {
        "TitleKey" => "`movie:${number}` | `tv:${number}`",
        "WireDate" | "CalendarDay" => "`${number}-${number}-${number}`",
        _ => "string",
    }
}

fn ty(ty: &Ty) -> String {
    match ty {
        Ty::Text => "string".into(),
        Ty::Int => "number".into(),
        Ty::Bool => "boolean".into(),
        Ty::List(inner) => format!("{}[]", self::ty(inner)),
        Ty::Map(inner) => format!("Record<string, {}>", self::ty(inner)),
        Ty::Named(name) => name.clone(),
    }
}

fn comment(out: &mut String, indent: &str, doc: Option<&String>) {
    if let Some(doc) = doc {
        let _ = writeln!(out, "{indent}/** {} */", doc.replace("*/", "* /"));
    }
}

fn field_list(out: &mut String, indent: &str, fields: &[Field]) {
    for field in fields {
        comment(out, indent, field.doc.as_ref());
        let mark = if field.required { "" } else { "?" };
        let _ = writeln!(out, "{indent}{}{mark}: {};", field.wire, ty(&field.ty));
    }
}

/// The whole file.
#[must_use]
pub fn write(items: &[Item]) -> String {
    let mut out = String::from("// Generated from the contract. Do not edit.\n\n");
    let _ = writeln!(out, "export const WIRE_VERSION = \"{WIRE_VERSION}\";");
    let _ = writeln!(out, "export const ABI_VERSION = {ABI_VERSION};");
    let _ = writeln!(
        out,
        "/** Every address the apps open. */\nexport const ADDRESS = {{"
    );
    for (name, value) in contract::address::ALL {
        let _ = writeln!(out, "  {name}: \"{value}\",");
    }
    let _ = writeln!(out, "}} as const;\n");
    for item in items {
        out.push('\n');
        comment(&mut out, "", item.doc.as_ref());
        match &item.shape {
            Shape::Struct(fields) => {
                let _ = writeln!(out, "export interface {} {{", item.name);
                field_list(&mut out, "  ", fields);
                out.push_str("}\n");
            }
            Shape::Words(words) => {
                let list: Vec<String> = words.iter().map(|word| format!("\"{word}\"")).collect();
                let _ = writeln!(
                    out,
                    "export type {} = {} | (string & {{}});",
                    item.name,
                    list.join(" | ")
                );
            }
            Shape::Fixed(word) => {
                let _ = writeln!(out, "export type {} = \"{word}\";", item.name);
            }
            Shape::Checked(_) => {
                let _ = writeln!(out, "export type {} = {};", item.name, template(&item.name));
            }
            Shape::Alias(inner) => {
                let _ = writeln!(out, "export type {} = {};", item.name, ty(inner));
            }
            Shape::Union {
                tag,
                common,
                variants,
            } => {
                let _ = writeln!(out, "export type {} =", item.name);
                for variant in variants {
                    let _ = writeln!(out, "  | {{");
                    comment(&mut out, "      ", variant.doc.as_ref());
                    let _ = writeln!(out, "      {tag}: \"{}\";", variant.word);
                    field_list(&mut out, "      ", common);
                    field_list(&mut out, "      ", &variant.fields);
                    let _ = writeln!(out, "    }}");
                }
                out.push_str("  ;\n");
            }
        }
    }
    out
}

/// `SectionKind` as the schema prefixes its values: `SECTION_KIND_`.
fn value_prefix(type_name: &str) -> String {
    let mut out = String::new();
    let mut before = ' ';
    for letter in type_name.chars() {
        if letter.is_ascii_uppercase() && (before.is_ascii_lowercase() || before.is_ascii_digit()) {
            out.push('_');
        }
        out.push(letter.to_ascii_uppercase());
        before = letter;
    }
    out.push('_');
    out
}

/// The word of every word enum by the schema's value name, for a client that decodes protobuf
/// into the domain types above (decision 86). A value this table lacks is a number the build does
/// not know, which reads as no word. `test` in `src/tests/decode.test.ts` holds the table to the
/// descriptor both ways.
#[must_use]
pub fn write_words(items: &[Item]) -> String {
    let mut out = String::from("// Generated from the contract. Do not edit.\n\n");
    out.push_str("export const WORDS: { readonly [type: string]: { readonly [value: string]: string } } = {\n");
    for item in items {
        let Shape::Words(words) = &item.shape else {
            continue;
        };
        let prefix = value_prefix(&item.name);
        let _ = writeln!(out, "  \"contract.v1.{}\": {{", item.name);
        for word in words {
            let name = word.to_uppercase().replace('-', "_");
            let _ = writeln!(out, "    \"{prefix}{name}\": \"{word}\",");
        }
        out.push_str("  },\n");
    }
    out.push_str("};\n\n");
    out.push_str(
        "/** The fields the JSON contract may leave out, by message. A protobuf scalar with no\n * presence reads as its default when absent; this says which of those the contract leaves out\n * rather than carries as false, 0 or empty. */\n",
    );
    out.push_str("export const OPTIONAL: { readonly [message: string]: readonly string[] } = {\n");
    for item in items {
        let Shape::Struct(fields) = &item.shape else {
            continue;
        };
        let names: Vec<String> = fields
            .iter()
            .filter(|field| !field.required)
            .map(|field| format!("\"{}\"", field.wire))
            .collect();
        if !names.is_empty() {
            let _ = writeln!(out, "  \"{}\": [{}],", item.name, names.join(", "));
        }
    }
    out.push_str("};\n");
    out
}
