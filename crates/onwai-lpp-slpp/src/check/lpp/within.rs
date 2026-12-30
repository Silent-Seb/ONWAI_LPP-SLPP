//! Conditions on one field that another part of the same information element decides.

use lpp_types::*;
use uper::{BitString, Findings, Segment, Severity};

use Segment::{Field, Item};

fn error(f: &mut Findings<'_>, clause: &'static str, at: &[Segment], text: String) {
    f.add(Severity::Error, clause, at, text);
}

/// "Not present unless `allowed`", for a field further down.
fn only(
    f: &mut Findings<'_>,
    clause: &'static str,
    at: &[Segment],
    present: bool,
    allowed: bool,
    when: &str,
) {
    if present && !allowed {
        error(f, clause, at, format!("may only be present {when}"));
    }
}

/// "Present if and only if `required`", for a field further down.
fn exactly(
    f: &mut Findings<'_>,
    clause: &'static str,
    at: &[Segment],
    present: bool,
    required: bool,
    when: &str,
) {
    if required && !present {
        error(f, clause, at, format!("must be present {when}"));
    }
    only(f, clause, at, present, required, when);
}

pub(super) fn request_location(v: &RequestLocationInformationR9IEs, f: &mut Findings<'_>) {
    let Some(common) = &v.common_ies_request_location_information else {
        return;
    };
    let ecid = v.ecid_request_location_information.is_some()
        || has!(v, group2, nr_ecid_request_location_information_r16);
    only(
        f,
        "6.4",
        &[
            Field("commonIEsRequestLocationInformation"),
            Field("triggeredReporting"),
        ],
        common.triggered_reporting.is_some(),
        ecid,
        "when E-CID or NR E-CID is requested",
    );
    // `locationEstimateAndMeasurementsRequired` is not in the text of the condition; it asks for an estimate, so it passes
    if common.location_information_type != LocationInformationType::LocationMeasurementsRequired {
        return;
    }
    let Some(gnss) = &v.a_gnss_request_location_information else {
        return;
    };
    let instructions = &gnss.gnss_positioning_instructions;
    for (name, present) in [
        (
            "ha-GNSS-Req-r15",
            has!(instructions, group1, ha_gnss_req_r15),
        ),
        (
            "ha-GNSS-MetricsReq-r17",
            has!(instructions, group2, ha_gnss_metrics_req_r17),
        ),
    ] {
        only(
            f,
            "6.5",
            &[
                Field("a-gnss-RequestLocationInformation"),
                Field("gnss-PositioningInstructions"),
                Field(name),
            ],
            present,
            false,
            "when a location estimate is asked for or preferred",
        );
    }
}

/// The integrity parameters of the assistance data go with bounds in the data they are about.
pub(super) fn position_calculation(v: &NRPositionCalculationAssistanceR16, f: &mut Findings<'_>) {
    let location = v
        .nr_trp_location_info_r16
        .iter()
        .flatten()
        .flat_map(|layer| &layer.trp_location_info_list_r16)
        .any(|trp| has!(trp, group1, nr_integrity_trp_location_bounds_r18));
    let beam = v
        .nr_dl_prs_beam_info_r16
        .iter()
        .flatten()
        .flatten()
        .flat_map(|trp| trp.dl_prs_beam_info_set_r16.iter().flatten().flatten())
        .any(|beam| has!(beam, group1, nr_integrity_beam_info_bounds_r18));
    let rtd = v
        .nr_rtd_info_r16
        .iter()
        .flat_map(|info| info.rtd_info_list_r16.iter().flatten())
        .any(|element| has!(element, group1, nr_integrity_rtd_info_bounds_r18));
    let power = v
        .group1
        .iter()
        .flat_map(|g| g.nr_trp_beam_antenna_info_r17.iter().flatten().flatten())
        .flat_map(|trp| trp.nr_trp_beam_antenna_angles_r17.iter().flatten())
        .flat_map(|angles| &angles.elevation_list_r17)
        .flat_map(|elevation| &elevation.beam_power_list_r17)
        .any(|p| has!(p, group1, nr_integrity_beam_power_bounds_r18));
    for (name, present, allowed, when) in [
        (
            "nr-IntegrityParametersTRP-LocationInfo-r18",
            has!(v, group2, nr_integrity_parameters_trp_location_info_r18),
            location,
            "with nr-IntegrityTRP-LocationBounds in nr-TRP-LocationInfo",
        ),
        (
            "nr-IntegrityParametersDL-PRS-BeamInfo-r18",
            has!(v, group2, nr_integrity_parameters_dl_prs_beam_info_r18),
            beam,
            "with nr-IntegrityBeamInfoBounds in nr-DL-PRS-BeamInfo",
        ),
        (
            "nr-IntegrityParametersRTD-Info-r18",
            has!(v, group2, nr_integrity_parameters_rtd_info_r18),
            rtd,
            "with nr-IntegrityRTD-InfoBounds in nr-RTD-Info",
        ),
        (
            "nr-IntegrityParametersTRP-BeamAntennaInfo-r18",
            has!(v, group2, nr_integrity_parameters_trp_beam_antenna_info_r18),
            power,
            "with nr-IntegrityBeamPowerBounds in nr-TRP-BeamAntennaInfo",
        ),
    ] {
        only(f, "6.4", &[Field(name)], present, allowed, when);
    }
}

/// `nr-PeriodicPRU-DL-Info` belongs to the DL-TDOA assistance data only.
pub(super) fn aod_assistance(v: &NRDLAoDProvideAssistanceDataR16, f: &mut Findings<'_>) {
    let pru = v
        .group2
        .as_ref()
        .and_then(|g| g.nr_periodic_assist_data_r19.as_ref())
        .is_some_and(|p| p.nr_periodic_pru_dl_info_r18.is_some());
    only(
        f,
        "6.5",
        &[
            Field("nr-PeriodicAssistData-r19"),
            Field("nr-PeriodicPRU-DL-Info-r18"),
        ],
        pru,
        false,
        "in the DL-TDOA assistance data",
    );
}

pub(super) fn tdoa_request(v: &NRDLTDOARequestAssistanceDataR16, f: &mut Findings<'_>) {
    let bit = |bits: Option<&BitString>, i| bits.is_some_and(|b| b.get(i));
    let pru = bit(
        v.group1
            .as_ref()
            .and_then(|g| g.nr_pos_calc_assistance_request_r17.as_ref()),
        6,
    );
    let alert = bit(
        v.group2
            .as_ref()
            .and_then(|g| g.nr_integrity_assistance_request_r18.as_ref()),
        1,
    );
    only(
        f,
        "6.5",
        &[Field("nr-PeriodicAssistDataReq-r18")],
        has!(v, group2, nr_periodic_assist_data_req_r18),
        pru || alert,
        "when pruInfo or serviceAlert is requested",
    );
}

pub(super) fn otdoa_assistance(v: &OTDOAProvideAssistanceData, f: &mut Findings<'_>) {
    let Some(group) = &v.group1 else { return };
    let reference = v.otdoa_reference_cell_info.as_ref();
    if let Some(nb) = &group.otdoa_reference_cell_info_nb_r14 {
        let at = |name| [Field("otdoa-ReferenceCellInfoNB-r14"), Field(name)];
        match (reference, nb.phys_cell_id_nb_r14) {
            (None, None) => error(
                f,
                "6.5",
                &at("physCellIdNB-r14"),
                "must be present without otdoa-ReferenceCellInfo".to_owned(),
            ),
            (Some(cell), Some(id)) if cell.phys_cell_id == id => error(
                f,
                "6.5",
                &at("physCellIdNB-r14"),
                "may only be present where it differs from physCellId of otdoa-ReferenceCellInfo"
                    .to_owned(),
            ),
            _ => {}
        }
        only(
            f,
            "6.5",
            &at("eutra-NumCRS-Ports-r14"),
            nb.eutra_num_crs_ports_r14.is_some(),
            reference.is_none(),
            "without otdoa-ReferenceCellInfo",
        );
    }
    let list = v.otdoa_neighbour_cell_info.is_some();
    for (i, cell) in group
        .otdoa_neighbour_cell_info_nb_r14
        .iter()
        .flatten()
        .enumerate()
    {
        let at = |name| [Field("otdoa-NeighbourCellInfoNB-r14"), Item(i), Field(name)];
        only(
            f,
            "6.5",
            &at("prsNeighbourCellIndex-r14"),
            cell.prs_neighbour_cell_index_r14.is_some(),
            list,
            "with otdoa-NeighbourCellInfo",
        );
        if list && cell.prs_neighbour_cell_index_r14.is_some() {
            continue;
        }
        let when = "without a corresponding cell in otdoa-NeighbourCellInfo";
        for (name, present) in [
            ("expectedRSTD-r14", cell.expected_rstd_r14.is_some()),
            (
                "expectedRSTD-Uncertainty-r14",
                cell.expected_rstd_uncertainty_r14.is_some(),
            ),
        ] {
            if !present {
                error(f, "6.5", &at(name), format!("must be present {when}"));
            }
        }
        if !list && cell.phys_cell_id_nb_r14.is_none() {
            error(
                f,
                "6.5",
                &at("physCellIdNB-r14"),
                "must be present without otdoa-NeighbourCellInfo".to_owned(),
            );
        }
    }
}

/// An EARFCN is given in the old field or in the extended one, not in both.
fn one_earfcn(f: &mut Findings<'_>, at: &[Segment], old: bool, extended: bool, with: &str) {
    if old && extended {
        error(
            f,
            "6.5",
            at,
            format!("must be absent when {with} is present"),
        );
    }
}

pub(super) fn otdoa_reference_fields(v: &OTDOAReferenceCellInfo, f: &mut Findings<'_>) {
    one_earfcn(
        f,
        &[Field("earfcnRef")],
        v.earfcn_ref.is_some(),
        has!(v, group1, earfcn_ref_v9a0),
        "earfcnRef-v9a0",
    );
    only(
        f,
        "6.5",
        &[Field("nr-LTE-fineTiming-Offset-r15")],
        has!(v, group4, nr_lte_fine_timing_offset_r15),
        has!(v, group3, nr_lte_sfn_offset_r15),
        "with nr-LTE-SFN-Offset",
    );
}

pub(super) fn otdoa_neighbour_fields(v: &OTDOANeighbourCellInfoElement, f: &mut Findings<'_>) {
    one_earfcn(
        f,
        &[Field("earfcn")],
        v.earfcn.is_some(),
        has!(v, group1, earfcn_v9a0),
        "earfcn-v9a0",
    );
}

pub(super) fn otdoa_measurement(v: &OTDOASignalMeasurementInformation, f: &mut Findings<'_>) {
    one_earfcn(
        f,
        &[Field("earfcnRef")],
        v.earfcn_ref.is_some(),
        has!(v, group1, earfcn_ref_v9a0),
        "earfcnRef-v9a0",
    );
}

pub(super) fn otdoa_neighbour_measurement(v: &NeighbourMeasurementElement, f: &mut Findings<'_>) {
    one_earfcn(
        f,
        &[Field("earfcnNeighbour")],
        v.earfcn_neighbour.is_some(),
        has!(v, group1, earfcn_neighbour_v9a0),
        "earfcnNeighbour-v9a0",
    );
}

pub(super) fn gnss_assistance(v: &AGNSSProvideAssistanceData, f: &mut Findings<'_>) {
    let observations = v
        .gnss_generic_assist_data
        .iter()
        .flatten()
        .any(|e| has!(e, group2, gnss_rtk_observations_r15));
    exactly(
        f,
        "6.5",
        &[
            Field("gnss-CommonAssistData"),
            Field("gnss-RTK-CommonObservationInfo-r15"),
        ],
        v.gnss_common_assist_data
            .as_ref()
            .is_some_and(|c| has!(c, group1, gnss_rtk_common_observation_info_r15)),
        observations,
        "when gnss-GenericAssistData has gnss-RTK-Observations",
    );
}

pub(super) fn sbas_navigation(v: &GNSSNavModelSatelliteElement, f: &mut Findings<'_>) {
    let GNSSOrbitModel::SbasECEF(orbit) = &v.gnss_orbit_model else {
        return;
    };
    let sbas_clock = match v.gnss_clock_model {
        GNSSClockModel::SbasClockModel(_) => true,
        GNSSClockModel::Unrecognized { .. } => return,
        _ => false,
    };
    exactly(
        f,
        "6.5",
        &[
            Field("gnss-OrbitModel"),
            Field("sbas-ECEF"),
            Field("sbasTo"),
        ],
        orbit.sbas_to.is_some(),
        !sbas_clock,
        "when gnss-ClockModel is not the SBAS clock model",
    );
}

/// Periodic delivery is only asked for data that can be delivered periodically.
pub(super) fn gnss_request(v: &AGNSSRequestAssistanceData, f: &mut Findings<'_>) {
    let common = v.gnss_common_assist_data_req.as_ref().is_some_and(|c| {
        has!(c, group3, gnss_integrity_service_alert_req_r17)
            || has!(c, group4, gnss_ssr_iod_update_req_r18)
    });
    let generic = v.gnss_generic_assist_data_req.iter().flatten().any(|e| {
        has!(e, group2, gnss_rtk_observations_req_r15)
            || has!(e, group2, glo_rtk_bias_information_req_r15)
            || has!(e, group2, gnss_rtk_mac_correction_differences_req_r15)
            || has!(e, group2, gnss_rtk_residuals_req_r15)
            || has!(e, group2, gnss_rtk_fkp_gradients_req_r15)
            || has!(e, group2, gnss_ssr_orbit_corrections_req_r15)
            || has!(e, group2, gnss_ssr_clock_corrections_req_r15)
            || has!(e, group2, gnss_ssr_code_bias_req_r15)
            || has!(e, group3, gnss_ssr_ura_req_r16)
            || has!(e, group3, gnss_ssr_phase_bias_req_r16)
            || has!(e, group3, gnss_ssr_stec_correction_req_r16)
            || has!(e, group3, gnss_ssr_gridded_correction_req_r16)
            || has!(e, group4, gnss_ssr_orbit_corrections_set2_req_r17)
            || has!(e, group4, gnss_ssr_clock_corrections_set2_req_r17)
            || has!(e, group4, gnss_ssr_ura_set2_req_r17)
    });
    only(
        f,
        "6.5",
        &[Field("gnss-PeriodicAssistDataReq-r15")],
        has!(v, group1, gnss_periodic_assist_data_req_r15),
        common || generic,
        "with a request for data that is delivered periodically",
    );
}

pub(super) fn reference_time_request(v: &GNSSReferenceTimeReq, f: &mut Findings<'_>) {
    let asked = |id| v.gnss_time_req_pref_list.iter().any(|g| g.gnss_id == id);
    exactly(
        f,
        "6.5",
        &[Field("gps-TOW-assistReq")],
        v.gps_tow_assist_req.is_some(),
        asked(GNSSIDGnssId::Gps),
        "when gnss-TimeReqPrefList has gps",
    );
    exactly(
        f,
        "6.5",
        &[Field("notOfLeapSecReq")],
        v.not_of_leap_sec_req.is_some(),
        asked(GNSSIDGnssId::Glonass),
        "when gnss-TimeReqPrefList has glonass",
    );
}

pub(super) fn navigation_list_request(v: &ReqNavListInfo, f: &mut Findings<'_>) {
    exactly(
        f,
        "6.5",
        &[Field("addNavparamReq")],
        v.add_navparam_req.is_some(),
        v.orbit_model_id_pref_list
            .as_ref()
            .is_none_or(|l| l.contains(&2)),
        "when orbitModelID-PrefList is absent or has 2",
    );
}

pub(super) fn grid_request(v: &GNSSLOSNLOSGriddedIndicationsReqR18, f: &mut Findings<'_>) {
    only(
        f,
        "6.5",
        &[Field("relativeLocationInfo-r18")],
        v.relative_location_info_r18.is_some(),
        v.grid_points_set_id_req_r18.is_some(),
        "with gridPointsSetID-Req",
    );
}

/// The fields that go with the form of `NR-UE-RxTx-TEG-Info` the measurements use.
pub(super) fn multi_rtt_teg(v: &NRMultiRTTSignalMeasurementInformationR16, f: &mut Findings<'_>) {
    let mut used = [false; 3];
    let mut unknown = false;
    let mut note = |info: Option<&NRUERxTxTEGInfoR17>| match info {
        Some(NRUERxTxTEGInfoR17::Case1R17(_)) => used[0] = true,
        Some(NRUERxTxTEGInfoR17::Case2R17(_)) => used[1] = true,
        Some(NRUERxTxTEGInfoR17::Case3R17(_)) => used[2] = true,
        Some(NRUERxTxTEGInfoR17::Unrecognized { .. }) => unknown = true,
        None => {}
    };
    for m in &v.nr_multi_rtt_meas_list_r16 {
        let group = m.group1.as_ref();
        note(group.and_then(|g| g.nr_ue_rx_tx_teg_info_r17.as_ref()));
        let extended = group.and_then(|g| g.nr_multi_rtt_additional_measurements_ext_r17.as_ref());
        for a in m
            .nr_multi_rtt_additional_measurements_r16
            .iter()
            .flatten()
            .chain(extended.into_iter().flatten())
        {
            note(
                a.group1
                    .as_ref()
                    .and_then(|g| g.nr_ue_rx_tx_teg_info_r17.as_ref()),
            );
        }
    }
    // a later form may be what a field goes with
    if unknown {
        return;
    }
    let [case1, case2, case3] = used;
    exactly(
        f,
        "6.5",
        &[Field("nr-SRS-TxTEG-Set-r17")],
        has!(v, group1, nr_srs_tx_teg_set_r17),
        case2 || case3,
        "when NR-UE-RxTx-TEG-Info is of case2 or case3",
    );
    for (name, present, allowed, when) in [
        (
            "nr-UE-RxTEG-TimingErrorMargin-r17",
            has!(v, group2, nr_ue_rx_teg_timing_error_margin_r17),
            case3,
            "when NR-UE-RxTx-TEG-Info is of case3",
        ),
        (
            "nr-UE-TxTEG-TimingErrorMargin-r17",
            has!(v, group2, nr_ue_tx_teg_timing_error_margin_r17),
            case2 || case3,
            "when NR-UE-RxTx-TEG-Info is of case2 or case3",
        ),
        (
            "nr-UE-RxTxTEG-TimingErrorMargin-r17",
            has!(v, group2, nr_ue_rx_tx_teg_timing_error_margin_r17),
            case1 || case2,
            "when NR-UE-RxTx-TEG-Info is of case1 or case2",
        ),
    ] {
        only(f, "6.5", &[Field(name)], present, allowed, when);
    }
}
