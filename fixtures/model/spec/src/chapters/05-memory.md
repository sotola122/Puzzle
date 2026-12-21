## Memory

The flash is 8 MiB. The factory image and the OTA slot have the same size so either can be booted.

### Flash layout

The partitions are drawn to scale below. The reserved tail keeps the region map aligned to the end of the flash.

```model
view: memory-map
space: flash
```

### Regions

The same partitions are listed with their start and end addresses.

```model
view: regions
space: flash
```

### Control registers

The sensor control block has two registers. The mode register is shown in bit form.

```model
view: register-map
register: ctrl.MODE
```

### Register fields

Every register of the block is expanded into its fields.

```model
view: registers
block: ctrl
```
