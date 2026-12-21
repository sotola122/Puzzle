## Hardware

The main board carries the MCU, one I2C temperature sensor, and a USB-C receptacle for power and development. Every table in this chapter is generated from the model.

### Pin map

The MCU pins used by the main board are listed below. Pins without a net or an IO entry are not connected and do not appear.

```model
view: io-map
board: main
component: U1
```

### Nets

Each net lists the pins that share it. The I2C nets are pulled up on the board.

```model
view: nets
board: main
```

### I2C bus

The sensor is the only device on the I2C bus. The bus runs at 400 kHz.

```model
view: bus-map
board: main
```

### Connector

The USB-C receptacle supplies 5 V and carries the development interface.

```model
view: connector
board: main
component: J1
```

### Block diagram

The diagram groups the components by board group and draws one edge per bus and per net. The ground net is left out because it would connect every component.

```model
view: block-diagram
board: main
direction: LR
exclude-nets: [GND*]
title: Sensor Gateway block diagram
```
