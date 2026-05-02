# Modesa

Modesa is a Rust/Axum web app for travel packing and trip-readiness Failure Mode and Effects Analysis (FMEA). Instead of treating every packing item equally, it scores how each trip function can fail by severity, occurrence, and detection risk, then returns prioritized controls, verification checkpoints, and post-trip learning recommendations.

## Features

- Deterministic FMEA scoring: severity × occurrence × detection-risk = RPN.
- Priority tiers with guardrails for severe, hard-to-detect failures.
- Trip readiness report sorted by action priority.
- Prevention, detection, and contingency action cards.
- Pre-departure verification timeline grouped by moment: night-before, bag-close, door, transit, arrival, and return.
- Post-trip learning fields for recurrence, control effectiveness, reusable templates, and lessons.
- Embedded browser dashboard served by the Rust binary.

## Install and run

Prerequisites: Rust stable with Cargo.

```bash
cd ~/builds/modesa
export PATH="$HOME/.cargo/bin:$PATH"
cargo run
```

Open <http://localhost:3000>. Set a custom port with:

```bash
PORT=8080 cargo run
```

## API usage

### `GET /`

Returns the embedded HTML/JavaScript dashboard.

### `GET /api/sample`

Returns representative sample trip data.

```bash
curl http://localhost:3000/api/sample
```

### `POST /api/analyze`

Accepts a JSON object with `trip` and `rows`, and returns an FMEA report.

```bash
curl -X POST http://localhost:3000/api/analyze \
  -H 'content-type: application/json' \
  --data @sample.json
```

Minimal request shape:

```json
{
  "trip": {
    "title": "Conference trip",
    "trip_type": "conference",
    "start_date": "2026-06-12",
    "end_date": "2026-06-18",
    "transport_mode": "flight",
    "travelers": ["Alex"],
    "bags": ["carry-on"],
    "constraint_tags": ["documents"],
    "destination_notes": "Presentation and hotel stay"
  },
  "rows": [
    {
      "id": "passport-validity",
      "process_area": "documents",
      "item_function": "Passport proves entry eligibility",
      "owner": "Alex",
      "bag_location": "personal item",
      "required_by": "night-before",
      "failure_mode": "expired or rule-limited passport",
      "cause": "valid date assumed without checking destination rule",
      "local_effect": "boarding rejected",
      "downstream_effect": "missed trip",
      "severity": 10,
      "occurrence": 3,
      "detection": 8,
      "current_control": "document folder",
      "confidence": "medium",
      "failure_occurred": false,
      "control_effective": null,
      "reusable_template_flag": true,
      "lesson_note": ""
    }
  ]
}
```

## Test and build commands

```bash
cd ~/builds/modesa
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt
cargo test
cargo build --release
```

## Notes

Modesa is not a medical, legal, visa, airline-policy, outdoor-safety, or accessibility compliance advisor. It helps prioritize household trip-prep controls and prompts travelers to verify authoritative sources when consequences are serious.
