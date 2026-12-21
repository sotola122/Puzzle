## Verification

The system test suite `sys` covers the power, network, and sensing requirements. The test plan document holds the headings that the items cite.

### Requirements coverage

The sensing requirements are listed for the professional variant. Requirements without a variant apply to both variants and are not shown here because the group filter excludes them.

```model
view: requirements
group: SNS
variant: pro
columns:
  - field: id
    title: ID
  - field: text
    title: Requirement
  - field: verified-by
    title: Verified by
```

### Test items

The sensing items are listed with their summary and expected result.

```model
view: test-items
suite: sys
area: SNS
```

### Test design cases

The test design cases are the review-level rows that the items refine.

```model
view: test-cases
table: [compact]
```

### Test coverage

The coverage view lists every heading in the scope of the suite and the item that covers it.

```model
view: test-coverage
suite: sys
```

### Traceability

The matrix crosses the test items with the requirements they verify.

```model
view: trace
rows: test.item
columns: requirements.requirement
rel: verifies
```
