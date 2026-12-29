/* nRF52840 with the Adafruit nRF52 bootloader and its SoftDevice S140
   kept (docs/implementation/engine.md, "Flash layout"). */
MEMORY
{
  /* The engine, from after the SoftDevice up to the bytecode region. */
  FLASH : ORIGIN = 0x00027000, LENGTH = 0x000DD000 - 0x00027000
  /* The MBR keeps the first 8 bytes of RAM; the SoftDevice is not
     enabled. */
  RAM : ORIGIN = 0x20000008, LENGTH = 256K - 8
}

/* The stack runs from the top of RAM down to the end of the statics
   (cortex-m-rt 0.7.7 sets `_stack_end` there). The pools must leave it
   96 KiB: the engine's `depth` capacity is measured against that. */
ASSERT(_stack_start - _stack_end >= 96K, "the engine's stack is under 96 KiB: shrink the pools");
