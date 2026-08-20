# map.md — backend/src/features/authentication

Authentication is the identity bounded context: registration, login, refresh,
logout, sessions, password recovery, and authorization helpers.

| directory | responsibility |
| --- | --- |
| `controllers/` | authentication HTTP adapters |
| `application/` | authentication use-case orchestration and security integration |
| `domain/` | identity lifecycle invariants |
