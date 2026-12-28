# Faults met while building the examples of `polygon`

## The STEP file of a thread cut into a pin is not a valid solid for OpenCascade

Input: `thread::cut` with `Thread::new(axis, find("M12"), Side::Outside, 23.4)` into a plain cylinder of the crest
diameter, 26.4 mm long, whose free end is at the start of the axis (the axis runs down, towards -z).

- The kernel measures 2529.51 mm³.
- OpenCascade reads the STEP file as a solid that is not valid, with 2331.38 mm³.
- `thread::rod` of the same thread is valid there, with 2188.73 mm³ (the kernel: 2190.22 mm³).

Expected: a valid solid with the volume that the kernel measures.

The design `bolt_and_spanner` therefore shows rings with slanted sides in place of a real thread.
