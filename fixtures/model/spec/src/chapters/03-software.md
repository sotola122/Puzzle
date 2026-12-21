## Software

The firmware is split into drivers, a service layer, and the application. Dependencies point downward only.

### Components

The components and their dependencies are listed below. The application owns the reading queue and the operating mode.

```model
view: components
```

### Component diagram

Arrows follow the `depends-on` links and the layers become subgraphs.

```model
view: component-diagram
```

### Interfaces

The drivers expose one function each. The application exposes a queue.

```model
view: interfaces
```

### Tasks

The sensor task runs every second. The MQTT task wakes when the reading queue is not empty.

```model
view: tasks
```

### Operating mode

The application moves between four states. A failed conversion or publication ends in the fault state, which returns to idle after the error is cleared.

```model
view: state-diagram
machine: mode
```

### Transition table

The same transitions are listed in text form for review.

```model
view: state-table
machine: mode
```
