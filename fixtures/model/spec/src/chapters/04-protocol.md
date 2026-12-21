## Protocol

The gateway exposes a REST API for configuration and publishes readings over MQTT. The OpenAPI and AsyncAPI files are the source of both the tables and the frame drawing.

### REST operations

The REST API has one read endpoint for readings and a configuration resource.

```model
view: operations
api: gw-api
```

### Operation detail

The parameters and responses of one operation are expanded below.

```model
view: operation
id: gw-api.listReadings
tables: [parameters, responses]
```

### MQTT messages

The gateway publishes readings and its own status. Both topics carry the serial number.

```model
view: messages
api: mqtt-gw
```

### Reading schema

The REST reading schema references the sensor object. The nesting is flattened into a table.

```model
view: schema
id: gw-api.Reading
```

### Frame layout

The MQTT payload is a fixed header followed by a variable-length measurement block. The layout is drawn from the `x-puzzle-frame` extension.

```model
view: frame
id: mqtt-gw.ReadingFrame
```

### Frame fields

The offsets and bit assignments of the frame are listed below.

```model
view: frame-table
id: mqtt-gw.ReadingFrame
```
