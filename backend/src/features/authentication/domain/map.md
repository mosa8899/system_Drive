# map.md — backend/src/features/authentication/domain

Authentication domain invariants remain isolated from HTTP handlers. Request
orchestration and security integration live in the sibling `application/` layer.
