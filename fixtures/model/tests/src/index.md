---
doc-id: SG-TEST-0001
version: 0.1.0
date: 2026-12-21
author: Sensor Gateway Team
revisions:
  - version: "0.1.0"
    date: "2026-12-21"
    note: First draft
    author: Sensor Gateway Team
---

# Sensor Gateway Test Plan

This plan holds the headings that the system test suite cites. The items themselves live in the model under `model/test/`.

## Power

The gateway is powered from the USB-C receptacle at 3.3 V. The current limit protects the adapter and the enclosure.

### Boot current

The gateway must reach idle mode within 2 s and stay below 40 mA. The debug probe is detached so its current does not count.

### Rail tolerance

The supply stays within 3.0 V to 3.6 V. The gateway must not reset at either end.

## Network

The gateway publishes to the broker every 60 s. The broker runs on the bench host.

### MQTT publish

Ten consecutive publications are observed on the reading topic. The interval and the sequence numbers are checked.

### Broker outage

The outage path is not run here. The broker lab suite covers it with a proxy that refuses connections.

### Destructive drop test

The drop test destroys the enclosure and is not run on engineering samples.

## Sensing

The temperature sensor is read over I2C. The chamber and the reference thermometer are calibrated once per quarter.

### Temperature accuracy

The chamber is held at a set point for 10 min and five publications are compared with the reference.

### Sensor timeout

The alert line is disconnected while the sensor is idle. The gateway must report the timeout and resume measurements within 5 s.
