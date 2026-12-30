# Open items

## Checks

`check` covers the header rules and the presence conditions that one message decides. A condition is **not checked** when it
depends on what was asked for or is supported (`…Req`, `…Sup`), on an earlier message or a serving cell, or on facts the
message does not carry (the duplex mode, the frequency band, the deployment).

Checked in part, in one direction only:

- `DBDS-*`, `BDS-GridMod*`, `GLO-CPB-*`, `DNavIC-*`, `NavIC-GridMod*`: that the field appears only for its GNSS; not that it
  is there whenever it was requested or is supported.
- `PerADReq` (`A-GNSS-RequestAssistanceData`, `NR-DL-TDOA-RequestAssistanceData`): that periodic delivery is only asked with
  data that allows it.
- `NotSameAsServ0` and `2`, `NotsameAsRef0`, `NotSameAsRef5` of the OTDOA assistance data, `NotSameAsRef0` to `3` of the OTDOA
  measurements: that an EARFCN is not given in both its forms.
- `Relative`: that a relative position comes with a grid point set.
- `NoPRS-AD1`, `NoPRS-AD3` (NB-IoT cells): what follows from whether the wideband lists are there. A neighbour is not
  compared with its corresponding cell.
- The GNSS conditions say nothing for a `gnss-ID` of a later version.
- `UEB` of `GNSS-PositioningInstructions` accepts `locationEstimateAndMeasurementsRequired`, which the condition does not name.

A condition that looks at another part of an information element does not look into other messages. With segmentation, what it
looks for may be in another segment (`RTK`: common observation information and observations).

Not checked in LPP:

- Conditions that compare a cell with the assistance data reference cell, where both can be in one message:
  `OTDOA-NeighbourCellInfoList` `NotsameAsRef1` to `4`, `InterFreq`, `NotSameAsRef6` and `7`; `OTDOA-NeighbourCellInfoListNB`
  `NotSameAsRef1` to `6`.
- `SV-ID` (`AlmanacBDS-AlmanacSet`): read literally it makes `bdsSvHealth` mandatory for every satellite, as `SV-ID` has no
  other values than the 0 to 63 it names; left until that is confirmed as meant.
- `NotSameForAllSV`: whether the reference times differ is not told where one is absent.
- Everything else that depends on the target device, the session or the radio: `NR`, `EUTRA`, `Segmentation`, `PerAD`,
  `PerADreq`, `CtrTrans`, `UEA`, `UEB` of the NR assistance data, `PRS`, `NB-IoT`, `H-SFN`, `ProvidedByServer0` to `2`,
  `AzElFine`, `3D`, `GLONASS-M`, `FDMA`, `MBS`, `Barometer`, the `pPRU`, `pIntegrity` and periodic (`p…`) requests, the
  `…Req` and `…Sup` families, `fta`, `TBS`, `NotSameAsServ1` and `3`, and the NB-IoT PRS configuration conditions (`PRS-Info`,
  `PRS-Info-NB`, `NPRS-Type1` and `2`, `Inband`, `NoPRS-AD2`).

The SLPP conditions (`FirstElement`) are all checked. Need codes (`Need ON`, `OP`, `OR`) are not checked.

Rules that need the state of a procedure are not part of `check` or `error_reply`: duplicates, a message type that is not
expected, stored segments, sequence numbers (LPP and SLPP 4.3, 5.4.3).

## Segmentation

Only the message segmentation of TS 37.355 4.3.5. Not the segmentation of broadcast assistance data
(`AssistanceDataSIBelement`), and not the splitting of a body itself: the caller decides what goes into which message.

## Interoperability

- An open type of length zero is rejected. X.691 (11.1.3.1, 11.2.1) makes the encoding of an empty value one zero octet, which
  is what is sent; a peer that sends none would not be understood.
