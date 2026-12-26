//! The `ttl_s` table against the schema, both ways, and the wire scan against prost's own writer.

use contract_proto::contract as p;
use contract_proto::prost::Message as _;
use contract_proto::ttl::{TTL_FIELDS, ttl_s};
use prost_reflect::DescriptorPool;

const DESCRIPTOR: &[u8] = include_bytes!("../generated/contract.descriptor.binpb");

/// Messages with a `ttl_s` that are not pages: a finder answer is never kept by the offline layer.
const NOT_PAGES: &[&str] = &["FoundSource"];

#[test]
fn the_table_names_every_page_with_a_ttl_and_its_field_number() {
    let pool = DescriptorPool::decode(DESCRIPTOR).expect("the checked in descriptor loads");
    let mut in_schema: Vec<(String, u32)> = pool
        .all_messages()
        .filter_map(|message| {
            let field = message.get_field_by_name("ttl_s")?;
            Some((message.name().to_string(), field.number()))
        })
        .filter(|(name, _)| !NOT_PAGES.contains(&name.as_str()))
        .collect();
    in_schema.sort();
    let mut table: Vec<(String, u32)> = TTL_FIELDS
        .iter()
        .map(|(name, number)| ((*name).to_string(), *number))
        .collect();
    table.sort();
    assert_eq!(
        table, in_schema,
        "contract_proto::ttl::TTL_FIELDS differs from the schema"
    );
}

#[test]
fn the_scan_reads_the_ttl_prost_wrote_and_skips_every_other_field() {
    let screen = p::Screen {
        name: Some(1),
        ttl_s: Some(77),
        ..Default::default()
    };
    assert_eq!(ttl_s("Screen", &screen.encode_to_vec()), Some(77));
    let nav = p::Nav {
        ttl_s: Some(300),
        ..Default::default()
    };
    assert_eq!(ttl_s("Nav", &nav.encode_to_vec()), Some(300));
    assert_eq!(ttl_s("Nav", &p::Nav::default().encode_to_vec()), None);
    assert_eq!(ttl_s("TitleDetail", &nav.encode_to_vec()), None);
    assert_eq!(ttl_s("Screen", &[0xff, 0xff, 0xff]), None);
}
