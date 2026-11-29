# Qualified laboratory defense memberships

Reference combat now resolves positive squad assignments and burrow protection
against current world entities using the same identity lookup as the civilian
census. Dangling assignments, wrong kinds, zero generations, malformed burrow
IDs and unavailable positive defense facts refuse advancement before combat
arrivals, damage or deaths. They can no longer create phantom soldiers or make a
civilian invulnerable.

Existing living-civilian defaults, qualified false membership bits, canonical
Squad/Burrow kind aliases and valid later generations remain supported. The
bounded effect budget accounts for the additional identity lookups. Combat round
cadence, damage and partitioned advancement semantics are unchanged.

Seven public-API regression tests cover invalid identities and keys, real
protection, valid aliases and generations, dead units, legacy defaults and
partition-invariant advancement. They were source-reviewed but not executed in
this session because the execution host became unavailable. See the
[implementation record](../IMPLEMENTATION_STATUS.d/2026-11-28-lab-defense-membership.md)
for the evidence limits.
