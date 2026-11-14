# Seed the correction and retraction benchmark

## Why

Memory Lab needs an executable starting point for comparing memory as evidence
changes. A small independently scored synthetic experiment makes the intended
semantics and failure controls reviewable before backend integration.

## What changes

- Add a dependency-free Rust package with deterministic core and CLI shell.
- Define a bounded assertion/retraction suite and an independent replay oracle.
- Compare a deliberately stale latest-assertion arm with active-record retention.
- Retain every observation, exact metric counts, and a readable summary.
- Provide a Nix environment and documented ownership/experimental boundaries.

## Scope

This change qualifies the lab seed. Real Mneme/Memory IR adapters, natural
language extraction/readers, derived rules, measured physical cost, held-out
effectiveness studies, and automatic production adoption are follow-up work.

## Acceptance

The seed runs with the documented command, refuses an existing destination,
keeps expected answers outside adapter inputs, exposes the negative baseline,
and passes independently meaningful semantic and output tests. Record which
checks actually ran before archiving the change.
