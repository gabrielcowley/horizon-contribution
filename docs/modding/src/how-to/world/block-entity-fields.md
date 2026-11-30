# Writing a block entity's fields

A Java block entity keeps its state in fields. Its own code writes a field, and only
afterwards decides what else to do: call `setChanged()` so the chunk is saved and
comparators re-read it, and call `level.sendBlockUpdated(...)` when clients must see the
change. A mod block entity's fields are its saved compound (`ModBlockEntityFields::nbt`),
and a server Host reads and writes them the same way.

```rust,ignore
let mut fields = entity.saved_fields(host)?;
fields.insert("Speed".into(), Tag::Int(speed));
if entity.set_saved_fields(host, fields)? {
    entity.set_changed(host)?;              // setChanged()
    if speed_shown_changed {
        host.block_entity_sync(position);   // sendBlockUpdated(...)
    }
}
```

## What a read and a write do

- `saved_fields` clones the compound and does nothing else. On a client it reads the
  client's copy.
- `set_saved_fields` replaces the compound in place and gives the entity a new revision
  (so a client's kept geometry of it redraws when the change reaches the client). `id`,
  `x`, `y`, `z` and `Items` in the compound are ignored: they aren't fields. It returns
  `Ok(false)` for equal fields, which keep the revision, and for fields nested deeper than
  `/data merge` accepts.
- Both refuse a vanilla block entity (`BlockEntityDataError::Unavailable`) and a handle to
  a block entity that was removed or replaced (`BlockEntityDataError::Stale`). A write on a
  client, or to an entity that is out of the world for its own tick, is `Stale` too: the
  tick changes its own entity through `ModBlockEntityView`.
- A write joins the open transaction: an abort puts the fields back.

## What a write leaves to the mod

A write runs none of vanilla's steps after a field write. Each is the mod's to ask for,
where the Java code it ports does:

| Vanilla | After a field write | Ask for it with |
|---|---|---|
| `BlockEntity.setChanged()`: the chunk is marked unsaved, `contents_changed` hooks run, comparators re-read the block | Not run: a chunk not otherwise changed may not be saved with the new fields | `entity.set_changed(host)` |
| `Level.sendBlockUpdated(...)`: clients get the block entity's update tag | Not run: clients keep the old fields | `host.block_entity_sync(position)` |
| The comparator update (`updateNeighbourForOutputSignal`) | Not run | `entity.set_changed(host)` runs it |

Nothing is loaded either: the entity is not saved and decoded again, and no same-state
block write redraws the block. That is what makes a write as cheap as a field write, and
what sets it apart from `merge_data` and `replace_data`, which follow `/data merge`: they
save, merge, load, mark the entity changed and send it, every time.

Use `replace_data` for data the entity must load (a vanilla block entity, or one whose
fields are read from its saved form elsewhere), and `set_saved_fields` for a mod's own
entity whose code changes its fields many times a tick, such as a machine network updating
every member it reaches.
