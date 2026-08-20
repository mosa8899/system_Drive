# map.md — backend/src/features/payments

Payments owns the direct P2P handshake, dispute lifecycle, evidence projection,
and customer enforcement. It never owns settlement funds.

| directory | responsibility |
| --- | --- |
| `controllers/` | payment and dispute transport |
| `domain/` | payment FSM, dispute, audit, and enforcement policies |
