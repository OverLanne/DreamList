# Domain fixtures

These are synthetic fixtures, never user data. `twenty_media` contains manifests only;
P03/P07 tests must generate the corresponding original files in a temporary library.

Valid individually: no_title, no_media, no_tabs, twenty_media, link_a, link_b.
Unknown schema and corrupt JSON must be rejected. duplicate_id_a/b share UUID and
number; duplicate_number has another UUID but repeats number 1. Those fixtures must
be diagnosed together during index rebuild, not silently renumbered.

These fixtures exercise note storage. To explore the interface with synthetic notes and cinema titles, run `cargo run --locked --release -- --demo`. The [README screenshots](../../README.md#dreamlist) use that in-memory library.
