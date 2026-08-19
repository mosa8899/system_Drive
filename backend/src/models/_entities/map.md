# map.md — backend/src/models/_entities

## Overview

This directory contains SeaORM entity definitions generated from the durable SQLite schema. Entities provide typed persistence access and relations; business decisions remain in domain policy modules.

## Module Architecture Pattern

Generated SeaORM entities with explicit columns and relations. Files mirror tables, while custom business behavior belongs in `backend/src/models` or `backend/src/domain` rather than generated modules.

## Exposed APIs & Hooks

Each entity exposes `Entity`, `Model`, `Column`, `Relation`, and `ActiveModel` through SeaORM. `prelude.rs` re-exports entity types for internal query composition.

## Internal Dependencies

Entities depend on `sea_orm`, serde derives, and foreign-key relations to sibling entities. They do not import controllers, domain policies, runtime projections, or frontend code.

## File Registry & Single Responsibilities

| file | responsibility |
| --- | --- |
| `*.rs` | typed SeaORM mapping for the table named by the file |
| `direct_p2p_visibility_audit.rs` | SeaORM mapping for Direct P2P admin visibility-access audit rows |
| `direct_p2p_violation_points.rs` | SeaORM mapping for append-only customer Direct P2P violation points |
| `prelude.rs` | generated entity re-exports |
| `mod.rs` | generated entity module registration |
| `map.md` | registry and generation rules for this entity module |

## Rules

- Keep columns synchronized with the ordered migrations.
- Prefer the project entity-generation workflow; do not place domain logic in generated files.
- Add every new entity to `mod.rs` and `prelude.rs` when generation is unavailable.
