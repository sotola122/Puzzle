## Data

Parameters, events, terms, hazards, and records are kept in the model so the text and the firmware use the same names.

### Parameters

The parameters are stored in NVS, RAM, or the factory partition. The range column is empty when a value has no range.

```model
view: parameters
```

### Events

Every event has one code and one source component.

```model
view: events
```

### Glossary

The glossary fixes the Japanese terms. The avoid column feeds the proofreading dictionary.

```model
view: glossary
```

### Hazards

The hazards are ordered by their risk priority number.

```model
view: fmea
```

### Timers

The timers are records of the timer kind. They are defined in the records file and shown with the generic table view.

```model
view: table
kind: records.timer
columns: [id, title, channel, mode, owner, period-us]
```
