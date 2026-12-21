---
doc-id: SG-SPEC-0001
version: 0.1.0
date: 2026-12-21
author: Sensor Gateway Team
features:
  - ESP-class MCU with an I2C temperature sensor
  - MQTT publication every 60 s
  - Idle current below 40 mA
  - Flash partitions for factory and OTA images
revisions:
  - version: "0.1.0"
    date: "2026-12-21"
    note: First draft
    author: Sensor Gateway Team
---

# Sensor Gateway Design

The Sensor Gateway reads a temperature sensor over I2C and publishes the value over MQTT. This document is the design baseline for the standard and professional variants.

## Overview

Both variants share the main board, the firmware image, and the MQTT topic layout. The professional variant adds a flash log and a configuration write API.

### System context

The gateway joins a 2.4 GHz access point, publishes to the broker, and serves a small REST API for configuration and diagnostics. A test bench plays the broker and the reference thermometer.

### Variants

The standard variant is the shipping configuration. The professional variant is built from the same sources with the flash log enabled.

[include](chapters/02-hardware.md)

[include](chapters/03-software.md)

[include](chapters/04-protocol.md)

[include](chapters/05-memory.md)

[include](chapters/06-data.md)

[include](chapters/07-verification.md)
