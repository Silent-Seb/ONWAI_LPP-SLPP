//! LPP, TS 37.355.

use std::any::Any;

use lpp_types::*;
use uper::{Codec, Fault, Finding, Findings, Reader, Segment, Severity};

use within::{
    aod_assistance, gnss_assistance, gnss_request, grid_request, multi_rtt_teg,
    navigation_list_request, otdoa_assistance, otdoa_measurement, otdoa_neighbour_fields,
    otdoa_neighbour_measurement, otdoa_reference_fields, position_calculation,
    reference_time_request, request_location, sbas_navigation, tdoa_request,
};

use super::{Header, exactly_if, field, header, ignored, needed_if, only_if, run};

/// Check one message: header rules, and the presence conditions that can be decided from the message alone.
///
/// The error is that of encoding, for a value built with something out of range.
pub fn check(message: &LPPMessage) -> Result<Vec<Finding>, Fault> {
    run(message, rule)
}

/// As [`check`], for a value that is not a whole message, such as an information element sent on its own.
pub fn check_value<T: Codec>(value: &T) -> Result<Vec<Finding>, Fault> {
    run(value, rule)
}

/// The Error message that clause 5.4.3 asks for in answer to `data`: `None` if `data` decodes, or if it can be told that it
/// is an Error or Abort message.
///
/// What depends on the state of a procedure (duplicates, a message type that is not expected, stored segments) is left to
/// the caller.
pub fn error_reply(data: &[u8]) -> Option<LPPMessage> {
    let fault = LPPMessage::from_uper(data).err()?;
    let (transaction_id, error_or_abort) = salvage(data);
    if error_or_abort {
        return None;
    }
    let error_cause = match fault.path.first() {
        Some(Segment::Field("lpp-MessageBody")) => CommonIEsErrorErrorCause::LppMessageBodyError,
        Some(_) => CommonIEsErrorErrorCause::LppMessageHeaderError,
        None => CommonIEsErrorErrorCause::Undefined,
    };
    Some(LPPMessage {
        transaction_id,
        end_transaction: true,
        sequence_number: None,
        acknowledgement: None,
        lpp_message_body: Some(LPPMessageBody::C1(LPPMessageBodyC1::Error(Error::ErrorR9(
            ErrorR9IEs {
                common_ies_error: Some(CommonIEsError { error_cause }),
                epdu_error: None,
                unknown_extensions: Default::default(),
            },
        )))),
    })
}

/// The transaction of a message that does not decode, and whether it is an Error or Abort, as far as the header can be read.
fn salvage(data: &[u8]) -> (Option<LPPTransactionID>, bool) {
    let mut transaction_id = None;
    let mut error_or_abort = false;
    // stops at the first thing that does not decode
    let _ = (|| -> uper::Result<()> {
        let r = &mut Reader::new(data);
        let has = [r.bit()?, r.bit()?, r.bit()?, r.bit()?];
        if has[0] {
            transaction_id = Some(LPPTransactionID::decode(r)?);
        }
        r.bit()?;
        if has[1] {
            r.constrained(0, 255)?;
        }
        if has[2] {
            Acknowledgement::decode(r)?;
        }
        // lpp-MessageBody: c1, then abort or error among its sixteen
        if has[3] && !r.bit()? {
            error_or_abort = matches!(r.bits(4)?, 6 | 7);
        }
        Ok(())
    })();
    (transaction_id, error_or_abort)
}

macro_rules! has {
    ($value:expr, $group:ident, $field:ident) => {
        $value.$group.as_ref().is_some_and(|g| g.$field.is_some())
    };
}

mod within;

fn rule(value: &dyn Any, f: &mut Findings<'_>) {
    macro_rules! on {
        ($($ty:ty => $check:ident,)*) => {
            // a type may be listed more than once
            $(if let Some(v) = value.downcast_ref::<$ty>() {
                $check(v, f);
            })*
        };
    }
    on! {
        LPPMessage => message,
        Abort => abort,
        Error => error,
        CommonIEsProvideLocationInformation => early_fix,
        NRDLPRSResourceSetR16 => prs_resource_set,
        NRTRPBeamAntennaInfoAzimuthElevationR17 => azimuth_elevation,
        GNSSGenericAssistDataElement => assist_data,
        GNSSGenericAssistDataReqElement => assist_data_req,
        GNSSSupportElement => support,
        GNSSGenericAssistDataSupportElement => assist_data_support,
        GNSSSystemTime => system_time,
        GNSSReferenceTime => reference_time,
        NetworkTimeCellIDEUTRA => network_time_cell,
        MeasuredResultsElement => measured_results,
        GNSSRTKReferenceStationInfoR15 => reference_station,
        PRSInfo => prs_info,
        OTDOAReferenceCellInfo => otdoa_reference_cell,
        OTDOANeighbourCellInfoElement => otdoa_neighbour_cell,
        GNSSSSROrbitCorrectionsR15 => orbit_corrections,
        GNSSSSRSTECCorrectionR16 => stec_corrections,
        GNSSSSRGriddedCorrectionR16 => gridded_corrections,
        ORBITIntegrityParametersR17 => orbit_integrity,
        STECIntegrityParametersR17 => stec_integrity,
        SSRGriddedCorrectionIntegrityParametersR17 => troposphere_integrity,
        NRDLTDOAProvideLocationInformationR16 => tdoa_location,
        NRDLAoDProvideLocationInformationR16 => aod_location,
        NRMultiRTTProvideLocationInformationR16 => multi_rtt_location,
        NRDLAIMLProvideLocationInformationR19 => aiml_location,
        NRDLTDOASignalMeasurementInformationR16 => tdoa_measurements,
        NRDLAoDAdditionalMeasurementElementR17 => aod_additional,
        NRPositionCalculationAssistanceR16 => trp_locations,
        BTBeaconInfoR18 => bt_beacons,
        RequestLocationInformationR9IEs => request_location,
        NRPositionCalculationAssistanceR16 => position_calculation,
        NRDLAoDProvideAssistanceDataR16 => aod_assistance,
        NRDLTDOARequestAssistanceDataR16 => tdoa_request,
        OTDOAProvideAssistanceData => otdoa_assistance,
        OTDOAReferenceCellInfo => otdoa_reference_fields,
        OTDOANeighbourCellInfoElement => otdoa_neighbour_fields,
        OTDOASignalMeasurementInformation => otdoa_measurement,
        NeighbourMeasurementElement => otdoa_neighbour_measurement,
        AGNSSProvideAssistanceData => gnss_assistance,
        GNSSNavModelSatelliteElement => sbas_navigation,
        AGNSSRequestAssistanceData => gnss_request,
        GNSSReferenceTimeReq => reference_time_request,
        ReqNavListInfo => navigation_list_request,
        GNSSLOSNLOSGriddedIndicationsReqR18 => grid_request,
        NRMultiRTTSignalMeasurementInformationR16 => multi_rtt_teg,
    }
}

fn message(v: &LPPMessage, f: &mut Findings<'_>) {
    let error_body = matches!(
        v.lpp_message_body,
        Some(LPPMessageBody::C1(LPPMessageBodyC1::Error(_)))
    );
    header(
        &Header {
            transaction_id: v.transaction_id.is_some(),
            end_transaction: v.end_transaction,
            sequence_number: v.sequence_number.is_some(),
            ack_requested: v.acknowledgement.as_ref().map(|a| a.ack_requested),
            ack_indicator: v
                .acknowledgement
                .as_ref()
                .is_some_and(|a| a.ack_indicator.is_some()),
            body: v.lpp_message_body.is_some(),
            error_body,
        },
        f,
    );
    match &v.lpp_message_body {
        Some(LPPMessageBody::MessageClassExtension(_)) => ignored(
            f,
            "lpp-MessageBody",
            "messageClassExtension: no message of this version",
        ),
        Some(LPPMessageBody::C1(
            LPPMessageBodyC1::Spare7
            | LPPMessageBodyC1::Spare6
            | LPPMessageBodyC1::Spare5
            | LPPMessageBodyC1::Spare4
            | LPPMessageBodyC1::Spare3
            | LPPMessageBodyC1::Spare2
            | LPPMessageBodyC1::Spare1
            | LPPMessageBodyC1::Spare0,
        )) => ignored(f, "lpp-MessageBody", "a spare message type"),
        _ => {}
    }
}

fn abort(v: &Abort, f: &mut Findings<'_>) {
    if matches!(
        v.critical_extensions,
        AbortCriticalExtensions::CriticalExtensionsFuture(_)
    ) {
        ignored(f, "criticalExtensions", "a later form, not comprehended");
    }
}

fn error(v: &Error, f: &mut Findings<'_>) {
    if matches!(v, Error::CriticalExtensionsFuture(_)) {
        ignored(
            f,
            "criticalExtensionsFuture",
            "a later form, not comprehended",
        );
    }
}

fn early_fix(v: &CommonIEsProvideLocationInformation, f: &mut Findings<'_>) {
    only_if(
        f,
        "6.4",
        "segmentationInfo-r14",
        has!(v, group3, segmentation_info_r14),
        !has!(v, group1, early_fix_report_r12),
        "without earlyFixReport",
    );
}

fn prs_resource_set(v: &NRDLPRSResourceSetR16, f: &mut Findings<'_>) {
    exactly_if(
        f,
        "6.4",
        "dl-PRS-ResourceTimeGap-r16",
        v.dl_prs_resource_time_gap_r16.is_some(),
        v.dl_prs_resource_repetition_factor_r16.is_some(),
        "with dl-PRS-ResourceRepetitionFactor",
    );
}

fn azimuth_elevation(v: &NRTRPBeamAntennaInfoAzimuthElevationR17, f: &mut Findings<'_>) {
    let elevation = v
        .elevation_list_r17
        .iter()
        .all(|e| e.elevation_r17.is_some());
    if v.azimuth_r17.is_none() && !elevation {
        f.add(
            Severity::Error,
            "6.4",
            &field("azimuth-r17"),
            "must be present where elevation is absent",
        );
    }
    only_if(
        f,
        "6.4",
        "azimuth-fine-r17",
        v.azimuth_fine_r17.is_some(),
        v.azimuth_r17.is_some(),
        "with azimuth",
    );
    for (i, e) in v.elevation_list_r17.iter().enumerate() {
        if e.elevation_fine_r17.is_some() && e.elevation_r17.is_none() {
            let at = [
                Segment::Field("elevationList-r17"),
                Segment::Item(i),
                Segment::Field("elevation-fine-r17"),
            ];
            f.add(
                Severity::Error,
                "6.4",
                &at,
                "may only be present with elevation",
            );
        }
    }
}

/// `None` for a GNSS of a later version, about which nothing can be said.
fn gnss(id: &GNSSID) -> Option<&GNSSIDGnssId> {
    match id.gnss_id {
        GNSSIDGnssId::Unrecognized(_) => None,
        ref known => Some(known),
    }
}

/// The fields that belong to one GNSS only: `(name, present, GNSS)`.
fn gnss_only(
    f: &mut Findings<'_>,
    id: &GNSSIDGnssId,
    fields: &[(&'static str, bool, GNSSIDGnssId)],
) {
    for (name, present, of) in fields {
        let when = match of {
            GNSSIDGnssId::Bds => "for gnss-ID bds",
            GNSSIDGnssId::Glonass => "for gnss-ID glonass",
            _ => "for gnss-ID navic",
        };
        only_if(f, "6.5", name, *present, id == of, when);
    }
}

fn sbas(f: &mut Findings<'_>, id: &GNSSIDGnssId, name: &'static str, present: bool) {
    exactly_if(
        f,
        "6.5",
        name,
        present,
        *id == GNSSIDGnssId::Sbas,
        "for gnss-ID sbas",
    );
}

fn assist_data(v: &GNSSGenericAssistDataElement, f: &mut Findings<'_>) {
    let Some(id) = gnss(&v.gnss_id) else { return };
    sbas(f, id, "sbas-ID", v.sbas_id.is_some());
    use GNSSIDGnssId::{Bds, Glonass, NavicV1610 as Navic};
    gnss_only(
        f,
        id,
        &[
            (
                "bds-DifferentialCorrections-r12",
                has!(v, group1, bds_differential_corrections_r12),
                Bds,
            ),
            (
                "bds-GridModel-r12",
                has!(v, group1, bds_grid_model_r12),
                Bds,
            ),
            (
                "glo-RTK-BiasInformation-r15",
                has!(v, group2, glo_rtk_bias_information_r15),
                Glonass,
            ),
            (
                "navic-DifferentialCorrections-r16",
                has!(v, group3, navic_differential_corrections_r16),
                Navic,
            ),
            (
                "navic-GridModel-r16",
                has!(v, group3, navic_grid_model_r16),
                Navic,
            ),
        ],
    );
}

fn assist_data_req(v: &GNSSGenericAssistDataReqElement, f: &mut Findings<'_>) {
    let Some(id) = gnss(&v.gnss_id) else { return };
    sbas(f, id, "sbas-ID", v.sbas_id.is_some());
    use GNSSIDGnssId::{Bds, Glonass, NavicV1610 as Navic};
    gnss_only(
        f,
        id,
        &[
            (
                "bds-DifferentialCorrectionsReq-r12",
                has!(v, group1, bds_differential_corrections_req_r12),
                Bds,
            ),
            (
                "bds-GridModelReq-r12",
                has!(v, group1, bds_grid_model_req_r12),
                Bds,
            ),
            (
                "glo-RTK-BiasInformationReq-r15",
                has!(v, group2, glo_rtk_bias_information_req_r15),
                Glonass,
            ),
            (
                "navic-DifferentialCorrectionsReq-r16",
                has!(v, group3, navic_differential_corrections_req_r16),
                Navic,
            ),
            (
                "navic-GridModelReq-r16",
                has!(v, group3, navic_grid_model_req_r16),
                Navic,
            ),
        ],
    );
}

fn support(v: &GNSSSupportElement, f: &mut Findings<'_>) {
    let Some(id) = gnss(&v.gnss_id) else { return };
    sbas(f, id, "sbas-IDs", v.sbas_ids.is_some());
}

fn assist_data_support(v: &GNSSGenericAssistDataSupportElement, f: &mut Findings<'_>) {
    let Some(id) = gnss(&v.gnss_id) else { return };
    sbas(f, id, "sbas-ID", v.sbas_id.is_some());
    use GNSSIDGnssId::{Bds, Glonass, NavicV1610 as Navic};
    gnss_only(
        f,
        id,
        &[
            (
                "bds-DifferentialCorrectionsSupport-r12",
                has!(v, group1, bds_differential_corrections_support_r12),
                Bds,
            ),
            (
                "bds-GridModelSupport-r12",
                has!(v, group1, bds_grid_model_support_r12),
                Bds,
            ),
            (
                "glo-RTK-BiasInformationSupport-r15",
                has!(v, group2, glo_rtk_bias_information_support_r15),
                Glonass,
            ),
            (
                "navic-DifferentialCorrectionsSupport-r16",
                has!(v, group3, navic_differential_corrections_support_r16),
                Navic,
            ),
            (
                "navic-GridModelSupport-r16",
                has!(v, group3, navic_grid_model_support_r16),
                Navic,
            ),
        ],
    );
}

fn system_time(v: &GNSSSystemTime, f: &mut Findings<'_>) {
    let Some(id) = gnss(&v.gnss_time_id) else {
        return;
    };
    only_if(
        f,
        "6.5",
        "notificationOfLeapSecond",
        v.notification_of_leap_second.is_some(),
        *id == GNSSIDGnssId::Glonass,
        "for gnss-TimeID glonass",
    );
    only_if(
        f,
        "6.5",
        "gps-TOW-Assist",
        v.gps_tow_assist.is_some(),
        *id == GNSSIDGnssId::Gps,
        "for gnss-TimeID gps",
    );
}

fn reference_time(v: &GNSSReferenceTime, f: &mut Findings<'_>) {
    only_if(
        f,
        "6.5",
        "referenceTimeUnc",
        v.reference_time_unc.is_some(),
        v.gnss_reference_time_for_cells.is_none(),
        "without gnss-ReferenceTimeForCells",
    );
}

/// `maxEARFCN`
const MAX_EARFCN: u32 = 65535;

fn network_time_cell(v: &NetworkTimeCellIDEUTRA, f: &mut Findings<'_>) {
    exactly_if(
        f,
        "6.5",
        "earfcn-v9a0",
        has!(v, group1, earfcn_v9a0),
        u32::from(v.earfcn) == MAX_EARFCN,
        "when earfcn is maxEARFCN",
    );
}

fn measured_results(v: &MeasuredResultsElement, f: &mut Findings<'_>) {
    exactly_if(
        f,
        "6.5",
        "arfcnEUTRA-v9a0",
        has!(v, group1, arfcn_eutra_v9a0),
        u32::from(v.arfcn_eutra) == MAX_EARFCN,
        "when arfcnEUTRA is maxEARFCN",
    );
}

fn reference_station(v: &GNSSRTKReferenceStationInfoR15, f: &mut Findings<'_>) {
    only_if(
        f,
        "6.5",
        "physicalReferenceStationInfo-r15",
        v.physical_reference_station_info_r15.is_some(),
        v.reference_station_indicator_r15
            == GNSSRTKReferenceStationInfoR15ReferenceStationIndicatorR15::NonPhysical,
        "for a non-physical reference station",
    );
}

fn prs_info(v: &PRSInfo, f: &mut Findings<'_>) {
    exactly_if(
        f,
        "6.5",
        "add-numDL-Frames-r14",
        has!(v, group1, add_num_dl_frames_r14),
        v.num_dl_frames == PRSInfoNumDLFrames::SfAddV1420,
        "when numDL-Frames is sf-add",
    );
}

fn otdoa_reference_cell(v: &OTDOAReferenceCellInfo, f: &mut Findings<'_>) {
    only_if(
        f,
        "6.5",
        "cpLengthCRS-r14",
        has!(v, group2, cp_length_crs_r14),
        v.prs_info.is_some(),
        "with prsInfo",
    );
}

fn otdoa_neighbour_cell(v: &OTDOANeighbourCellInfoElement, f: &mut Findings<'_>) {
    only_if(
        f,
        "6.5",
        "cpLengthCRS-r14",
        has!(v, group2, cp_length_crs_r14),
        v.prs_info.is_some(),
        "with prsInfo",
    );
}

/// A field of each element of a list that goes with integrity parameters of the whole.
fn with_parameters(
    f: &mut Findings<'_>,
    list: &'static str,
    name: &'static str,
    parameters: bool,
    present: impl Iterator<Item = bool>,
) {
    for (i, present) in present.enumerate() {
        if present != parameters {
            let text = if parameters {
                "must be present with the integrity parameters"
            } else {
                "may only be present with the integrity parameters"
            };
            let at = [Segment::Field(list), Segment::Item(i), Segment::Field(name)];
            f.add(Severity::Error, "6.5", &at, text);
        }
    }
}

fn orbit_corrections(v: &GNSSSSROrbitCorrectionsR15, f: &mut Findings<'_>) {
    with_parameters(
        f,
        "ssr-OrbitCorrectionList-r15",
        "ssr-IntegrityOrbitBounds-r17",
        has!(v, group1, orbit_integrity_parameters_r17),
        v.ssr_orbit_correction_list_r15
            .iter()
            .map(|e| has!(e, group1, ssr_integrity_orbit_bounds_r17)),
    );
}

fn stec_corrections(v: &GNSSSSRSTECCorrectionR16, f: &mut Findings<'_>) {
    with_parameters(
        f,
        "stec-SatList-r16",
        "stec-IntegrityErrorBounds-r17",
        has!(v, group1, stec_integrity_parameters_r17),
        v.stec_sat_list_r16
            .iter()
            .map(|e| has!(e, group1, stec_integrity_error_bounds_r17)),
    );
}

fn gridded_corrections(v: &GNSSSSRGriddedCorrectionR16, f: &mut Findings<'_>) {
    let parameters = has!(v, group1, ssr_gridded_correction_integrity_parameters_r17);
    for (i, element) in v.grid_list_r16.iter().enumerate() {
        let Some(delay) = &element.troposperic_delay_correction_r16 else {
            continue;
        };
        if has!(delay, group1, tropo_delay_integrity_error_bounds_r17) != parameters {
            let at = [
                Segment::Field("gridList-r16"),
                Segment::Item(i),
                Segment::Field("tropospericDelayCorrection-r16"),
                Segment::Field("tropoDelayIntegrityErrorBounds-r17"),
            ];
            let text = if parameters {
                "must be present with the integrity parameters"
            } else {
                "may only be present with the integrity parameters"
            };
            f.add(Severity::Error, "6.5", &at, text);
        }
    }
    exactly_if(
        f,
        "6.5",
        "troposphericDelayQualityIndicator-r16",
        v.tropospheric_delay_quality_indicator_r16.is_some(),
        v.grid_list_r16
            .iter()
            .any(|e| e.troposperic_delay_correction_r16.is_some()),
        "when gridList has tropospericDelayCorrection",
    );
}

fn orbit_integrity(v: &ORBITIntegrityParametersR17, f: &mut Findings<'_>) {
    exactly_if(
        f,
        "6.5",
        "orbitRangeRateErrorCorrelationTime-r17",
        v.orbit_range_rate_error_correlation_time_r17.is_some(),
        v.orbit_range_error_correlation_time_r17.is_some(),
        "with orbitRangeErrorCorrelationTime",
    );
}

fn stec_integrity(v: &STECIntegrityParametersR17, f: &mut Findings<'_>) {
    exactly_if(
        f,
        "6.5",
        "ionoRangeRateErrorCorrelationTime-r17",
        v.iono_range_rate_error_correlation_time_r17.is_some(),
        v.iono_range_error_correlation_time_r17.is_some(),
        "with ionoRangeErrorCorrelationTime",
    );
}

fn troposphere_integrity(v: &SSRGriddedCorrectionIntegrityParametersR17, f: &mut Findings<'_>) {
    exactly_if(
        f,
        "6.5",
        "troposphereRangeRateErrorCorrelationTime-r17",
        v.troposphere_range_rate_error_correlation_time_r17
            .is_some(),
        v.troposphere_range_error_correlation_time_r17.is_some(),
        "with troposphereRangeErrorCorrelationTime",
    );
}

/// `location-Coordinates` belongs to the elements of a list of instances, and only there; `location-Source` only there.
fn instance(
    f: &mut Findings<'_>,
    at: &[Segment],
    in_list: bool,
    coordinates: (&'static str, bool),
    source: (&'static str, bool),
) {
    let mut add = |name, text: &str| {
        let at = [at, &field(name)].concat();
        f.add(Severity::Error, "6.5", &at, text.to_owned());
    };
    if in_list && !coordinates.1 {
        add(coordinates.0, "must be present in a list of instances");
    }
    if !in_list && coordinates.1 {
        add(coordinates.0, "may only be present in a list of instances");
    }
    if !in_list && source.1 {
        add(source.0, "may only be present in a list of instances");
    }
}

/// The batch forms replace the single ones.
fn batch(f: &mut Findings<'_>, name: &'static str, instances: bool, single: bool) {
    only_if(
        f,
        "6.5",
        name,
        instances,
        !single,
        "without the single form",
    );
}

macro_rules! location {
    ($f:ident, $single:expr, $list:expr, $single_name:literal, $list_name:literal) => {
        if let Some(l) = $single {
            instance(
                $f,
                &field($single_name),
                false,
                (
                    "locationCoordinates-r17",
                    has!(l, group1, location_coordinates_r17),
                ),
                ("locationSource-r17", has!(l, group1, location_source_r17)),
            );
        }
        for (i, l) in $list.into_iter().flatten().enumerate() {
            instance(
                $f,
                &[Segment::Field($list_name), Segment::Item(i)],
                true,
                (
                    "locationCoordinates-r17",
                    has!(l, group1, location_coordinates_r17),
                ),
                ("locationSource-r17", has!(l, group1, location_source_r17)),
            );
        }
    };
}

fn tdoa_location(v: &NRDLTDOAProvideLocationInformationR16, f: &mut Findings<'_>) {
    let group = v.group1.as_ref();
    batch(
        f,
        "nr-DL-TDOA-SignalMeasurementInstances-r17",
        has!(v, group1, nr_dl_tdoa_signal_measurement_instances_r17),
        v.nr_dl_tdoa_signal_measurement_information_r16.is_some(),
    );
    batch(
        f,
        "nr-DL-TDOA-LocationInformationInstances-r17",
        has!(v, group1, nr_dl_tdoa_location_information_instances_r17),
        v.nr_dl_tdoa_location_information_r16.is_some(),
    );
    location!(
        f,
        &v.nr_dl_tdoa_location_information_r16,
        group.and_then(|g| g.nr_dl_tdoa_location_information_instances_r17.as_ref()),
        "nr-dl-tdoa-LocationInformation-r16",
        "nr-DL-TDOA-LocationInformationInstances-r17"
    );
}

fn aod_location(v: &NRDLAoDProvideLocationInformationR16, f: &mut Findings<'_>) {
    let group = v.group1.as_ref();
    batch(
        f,
        "nr-DL-AoD-SignalMeasurementInstances-r17",
        has!(v, group1, nr_dl_aod_signal_measurement_instances_r17),
        v.nr_dl_aod_signal_measurement_information_r16.is_some(),
    );
    batch(
        f,
        "nr-DL-AoD-LocationInformationInstances-r17",
        has!(v, group1, nr_dl_aod_location_information_instances_r17),
        v.nr_dl_aod_location_information_r16.is_some(),
    );
    location!(
        f,
        &v.nr_dl_aod_location_information_r16,
        group.and_then(|g| g.nr_dl_aod_location_information_instances_r17.as_ref()),
        "nr-dl-AoD-LocationInformation-r16",
        "nr-DL-AoD-LocationInformationInstances-r17"
    );
}

fn multi_rtt_location(v: &NRMultiRTTProvideLocationInformationR16, f: &mut Findings<'_>) {
    batch(
        f,
        "nr-Multi-RTT-SignalMeasurementInstances-r17",
        has!(v, group1, nr_multi_rtt_signal_measurement_instances_r17),
        v.nr_multi_rtt_signal_measurement_information_r16.is_some(),
    );
}

fn aiml_location(v: &NRDLAIMLProvideLocationInformationR19, f: &mut Findings<'_>) {
    batch(
        f,
        "nr-DL-AIML-LocationInformationInstances-r19",
        v.nr_dl_aiml_location_information_instances_r19.is_some(),
        v.nr_dl_aiml_location_information_r19.is_some(),
    );
    if let Some(l) = &v.nr_dl_aiml_location_information_r19 {
        instance(
            f,
            &field("nr-DL-AIML-LocationInformation-r19"),
            false,
            (
                "locationCoordinates-r19",
                l.location_coordinates_r19.is_some(),
            ),
            ("locationSource-r19", l.location_source_r19.is_some()),
        );
    }
    let list = v
        .nr_dl_aiml_location_information_instances_r19
        .iter()
        .flatten();
    for (i, l) in list.enumerate() {
        instance(
            f,
            &[
                Segment::Field("nr-DL-AIML-LocationInformationInstances-r19"),
                Segment::Item(i),
            ],
            true,
            (
                "locationCoordinates-r19",
                l.location_coordinates_r19.is_some(),
            ),
            ("locationSource-r19", l.location_source_r19.is_some()),
        );
    }
}

fn tdoa_measurements(v: &NRDLTDOASignalMeasurementInformationR16, f: &mut Findings<'_>) {
    let teg = v.nr_dl_tdoa_meas_list_r16.iter().any(|m| {
        let extended = m
            .group1
            .as_ref()
            .and_then(|g| g.nr_dl_tdoa_additional_measurements_ext_r17.as_ref());
        has!(m, group1, nr_ue_rx_teg_id_r17)
            || m.nr_dl_tdoa_additional_measurements_r16
                .iter()
                .flatten()
                .chain(extended.into_iter().flatten())
                .any(|a| has!(a, group1, nr_ue_rx_teg_id_r17))
    });
    only_if(
        f,
        "6.5",
        "nr-UE-RxTEG-TimingErrorMargin-r17",
        has!(v, group1, nr_ue_rx_teg_timing_error_margin_r17),
        teg,
        "with nr-UE-Rx-TEG-ID",
    );
}

fn aod_additional(v: &NRDLAoDAdditionalMeasurementElementR17, f: &mut Findings<'_>) {
    needed_if(
        f,
        "6.5",
        "nr-DL-PRS-RSRP-ResultDiff-r17",
        v.nr_dl_prs_rsrp_result_diff_r17.is_some(),
        v.nr_dl_prs_first_path_rsrp_result_diff_r17.is_none(),
        "without nr-DL-PRS-FirstPathRSRP-ResultDiff",
    );
}

fn trp_locations(v: &NRPositionCalculationAssistanceR16, f: &mut Findings<'_>) {
    let first = v.nr_trp_location_info_r16.iter().flatten().next();
    if first.is_some_and(|l| l.reference_point_r16.is_none()) {
        let at = [
            Segment::Field("nr-TRP-LocationInfo-r16"),
            Segment::Item(0),
            Segment::Field("referencePoint-r16"),
        ];
        f.add(
            Severity::Error,
            "6.4",
            &at,
            "must be present in the first entry",
        );
    }
}

fn bt_beacons(v: &BTBeaconInfoR18, f: &mut Findings<'_>) {
    let Some(first) = v.bt_beacon_info_list_r18.first() else {
        return;
    };
    let fields = [
        (
            "bt-LCS-GCS-TranslationParameter-r18",
            first.bt_lcs_gcs_translation_parameter_r18.is_some(),
        ),
        (
            "bt-antArrayConfig-r18",
            first.bt_ant_array_config_r18.is_some(),
        ),
        (
            "bt-antElementList-r18",
            first.bt_ant_element_list_r18.is_some(),
        ),
        (
            "bt-antSwitchingPattern-r18",
            first.bt_ant_switching_pattern_r18.is_some(),
        ),
        (
            "bt-AoDTransmConfig-r18",
            first.bt_aod_transm_config_r18.is_some(),
        ),
    ];
    for (name, present) in fields {
        if !present {
            let at = [
                Segment::Field("bt-BeaconInfoList-r18"),
                Segment::Item(0),
                Segment::Field(name),
            ];
            f.add(
                Severity::Error,
                "6.5",
                &at,
                "must be present in the first element",
            );
        }
    }
}
