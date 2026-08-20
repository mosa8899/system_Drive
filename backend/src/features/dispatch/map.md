# map.md — backend/src/features/dispatch

Dispatch owns durable offer creation, matching, acceptance, decline, timeout,
and continuation recovery.

| directory | responsibility |
| --- | --- |
| `controllers/` | dispatch offer transport |
| `domain/` | matching and offer state policies |
