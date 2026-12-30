# Open items

## Checks

`check` covers the header rules and the presence conditions that one message decides. A condition is **not checked** when it
depends on what was asked for or is supported (`…Req`, `…Sup`, `PerADReq`), on an earlier message or a serving cell, or on
facts the message does not carry (the duplex mode, the frequency band).

Checked in part:

- `DBDS-*`, `BDS-GridMod*`, `GLO-CPB-*`, `DNavIC-*`, `NavIC-GridMod*`: that the field appears only for its GNSS; not that it
  is there whenever it was requested or is supported.
- The GNSS conditions say nothing for a `gnss-ID` of a later version.

Not checked in LPP, by information element and condition name. Some of these could be decided from one message and have not
been written (`NR-PositionCalculationAssistance` `Integrity1` to `Integrity4`, the `NotSameAsRef…` family, `SV-ID`):

| Information element | Conditions |
|---|---|
| `NR-PositionCalculationAssistance` | `Integrity1`, `Integrity2`, `Integrity3`, `Integrity4` |
| `CommonIEsRequestCapabilities` | `NR` |
| `CommonIEsProvideCapabilities` | `NR`, `Segmentation` |
| `CommonIEsRequestAssistanceData` | `NR`, `Segmentation`, `EUTRA`, `PerADreq` |
| `OTDOA-ReferenceCellInfo` | `NR`, `NotSameAsServ0`, `NotSameAsServ1`, `NotSameAsServ2`, `PRS`, `NotSameAsServ3`, `FineOffset` |
| `GNSS-TargetDeviceErrorCauses` | `NR` |
| `NR-ECID-TargetDeviceErrorCauses` | `NR` |
| `NR-DL-TDOA-TargetDeviceErrorCauses` | `NR` |
| `NR-DL-AoD-TargetDeviceErrorCauses` | `NR` |
| `NR-Multi-RTT-TargetDeviceErrorCauses` | `NR` |
| `NR-DL-AIML-TargetDeviceErrorCauses` | `NR` |
| `CommonIEsProvideLocationInformation` | `Segmentation` |
| `CommonIEsProvideAssistanceData` | `PerAD` |
| `CommonIEsRequestLocationInformation` | `ECID` |
| `LCS-GCS-TranslationParameter` | `AzElFine` |
| `NR-DL-PRS-Info` | `NotSame` |
| `NR-PeriodicAssistData` | `dl-TDOA` |
| `NR-PeriodicAssistDataReq` | `pPRU`, `pIntegrity` |
| `NR-PositionCalculationAssistance` | `Integrity3`, `Integrity4` |
| `NR-TRP-BeamAntennaInfo` | `AzOpt`, `ElOpt` |
| `OTDOA-ReferenceCellInfoNB` | `NotSameAsServ1`, `NotSameAsServ2`, `NoPRS-AD1`, `NoPRS-AD2`, `Inband`, `NoPRS-AD3`, `NPRS-Type1`, `NPRS-Type2` |
| `PRS-Info` | `Occ-Grp`, `PRS-FH` |
| `OTDOA-NeighbourCellInfoList` | `NotsameAsRef0`, `NotsameAsRef1`, `NotsameAsRef2`, `NotsameAsRef3`, `NotsameAsRef4`, `NotSameAsRef5`, `InterFreq`, `TBS`, `NotSameAsRef6`, `NotSameAsRef7` |
| `OTDOA-NeighbourCellInfoListNB` | `NotSameAsRef5`, `NotSameAsRef6`, `NoPRS-AD1`, `NoPRS-AD2`, `Inband`, `NoPRS-AD3`, `NotSameAsRef1`, `NotSameAsRef2`, `NotSameAsRef3`, `NotSameAsRef4`, `PRS-AD` |
| `PRS-Info-NB` | `Inband`, `Standalone/Guardband`, `NPRS-ID`, `MutingA`, `PartA`, `MutingB`, `PartB`, `PartA-TDD`, `SIB1-TDD` |
| `OTDOA-SignalMeasurementInformation` | `NotSameAsRef1`, `NotSameAsRef2`, `NotSameAsRef3`, `NotSameAsRef0`, `ProvidedByServer0`, `ProvidedByServer1`, `ProvidedByServer2`, `NB-IoT`, `H-SFN` |
| `OTDOA-SignalMeasurementInformation-NB` | `NotSameAsRef2`, `NotSameAsRef0`, `ProvidedByServer0`, `ProvidedByServer1`, `ProvidedByServer2`, `NB-IoT`, `H-SFN` |
| `ECID-SignalMeasurementInformation` | `NB-IoT` |
| `A-GNSS-ProvideAssistanceData` | `CtrTrans` |
| `NR-DL-TDOA-ProvideAssistanceData` | `CtrTrans`, `UEB` |
| `NR-DL-AoD-ProvideAssistanceData` | `CtrTrans`, `UEB`, `UEA` |
| `GNSS-CommonAssistData` | `RTK` |
| `NetworkTime` | `GNSSsynch` |
| `GNSS-LOS-NLOS-GridPoints` | `3D` |
| `NavModel-SBAS-ECEF` | `ClockModel` |
| `AlmanacBDS-AlmanacSet` | `NotSameForAllSV`, `SV-ID` |
| `AlmanacNavIC-AlmanacSet` | `NotSameForAllSV` |
| `AlmanacNavIC-AlmanacSet2` | `NotSameForAllSV` |
| `UTC-ModelSet3` | `GLONASS-M` |
| `GNSS-AuxiliaryInformation` | `FDMA` |
| `A-GNSS-RequestAssistanceData` | `CommonADReq`, `GenADReq`, `PerADReq` |
| `NR-DL-TDOA-RequestAssistanceData` | `PerADReq` |
| `NR-DL-AoD-RequestAssistanceData` | `PerADReq` |
| `GNSS-CommonAssistDataReq` | `RefTimeReq`, `RefLocReq`, `IonoModReq`, `EOPReq`, `ARPReq`, `AuxARPReq`, `PointsReq`, `IntServiceReq`, `IntAlertReq`, `IODUpdateReq` |
| `GNSS-GenericAssistDataReq` | `TimeModReq`, `DGNSS-Req`, `NavModReq`, `RTIReq`, `DataBitsReq`, `AcquAssistReq`, `AlmanacReq`, `UTCModReq`, `AuxInfoReq`, `RTK-OSR-Req`, `MAC-Req`, `Res-Req`, `FKP-Req`, `OC-Req`, `CC-Req`, `CB-Req`, `URA-Req`, `PB-Req`, `STEC-Req`, `Grid-Req`, `OC2-Req`, `CC2-Req`, `URA2-Req`, `LOS-GridReq`, `SatPCV-Req` |
| `GNSS-SSR-OrbitCorrectionsSet2Req` | `OC2-Req` |
| `GNSS-SSR-ClockCorrectionsSet2Req` | `CC2-Req` |
| `GNSS-PeriodicAssistDataReq` | `pOSR`, `pCPB`, `pMAC`, `pRes`, `pFKP`, `pOC`, `pCC`, `pCB`, `pURA`, `pPB`, `pSTEC`, `pGrid`, `pDNU`, `pOC2`, `pCC2`, `pURA2`, `pPCV` |
| `GNSS-ReferenceTimeReq` | `gps`, `glonass` |
| `GNSS-IonosphericModelReq` | `klobuchar`, `nequick`, `klobuchar2`, `neQuick2` |
| `GNSS-NavigationModelReq` | `orbitModelID-2` |
| `GNSS-LOS-NLOS-GriddedIndicationsReq` | `Relative` |
| `GNSS-PositioningInstructions` | `UEB` |
| `A-GNSS-ProvideCapabilities` | `fta` |
| `GNSS-ReferenceTimeSupport` | `fta` |
| `GNSS-CommonAssistanceDataSupport` | `RefTimeSup`, `RefLocSup`, `IonoModSup`, `EOPSup`, `ARPSup`, `AuxARPSup`, `IntServiceSup`, `IntAlertSup`, `IODUpdateSup` |
| `GNSS-GenericAssistanceDataSupport` | `TimeModSup`, `DGNSS-Sup`, `NavModSup`, `RTISup`, `DataBitsSup`, `AcquAssistSup`, `AlmanacSup`, `UTCModSup`, `AuxInfoSup`, `RTK-OSR-Sup`, `MAC-Sup`, `Res-Sup`, `FKP-Sup`, `OC-Sup`, `CC-Sup`, `CB-Sup`, `URA-Sup`, `PB-Sup`, `STEC-Sup`, `Grid-Sup`, `OC2-Sup`, `CC2-Sup`, `URA2-Sup`, `LOS-NLOS-Grid-Sup`, `SatPCV-Sup` |
| `TBS-MeasurementInformation` | `MBS` |
| `Sensor-MeasurementInformation` | `Barometer` |
| `NR-Multi-RTT-SignalMeasurementInformation` | `Case2-3`, `TEGCase3`, `TEGCase2-3`, `TEGCase1-2` |

The SLPP conditions (`FirstElement`) are all checked. Need codes (`Need ON`, `OP`, `OR`) are not checked.

Rules that need the state of a procedure are not part of `check` or `error_reply`: duplicates, a message type that is not
expected, stored segments, sequence numbers (LPP and SLPP 4.3, 5.4.3).

## Segmentation

Only the message segmentation of TS 37.355 4.3.5. Not the segmentation of broadcast assistance data
(`AssistanceDataSIBelement`), and not the splitting of a body itself: the caller decides what goes into which message.

## Interoperability

- An open type of length zero is rejected. X.691 (11.1.3.1, 11.2.1) makes the encoding of an empty value one zero octet, which
  is what is sent; a peer that sends none would not be understood.
