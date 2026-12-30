//! Presence conditions that another part of the same information element decides. The values are written in the
//! textual form of the `serde` feature.
#![cfg(feature = "serde")]

use onwai_lpp_slpp::{Codec, lpp};
use serde_json::{Value, json};

/// The paths of the errors found in the value `json` describes, which must encode.
fn errors<T: Codec + serde::de::DeserializeOwned>(json: Value) -> Vec<String> {
    let value: T = serde_json::from_value(json).expect("a value of the type");
    lpp::check_value(&value)
        .expect("encodes")
        .iter()
        .map(|f| {
            let text = f.to_string();
            let head = text.split(": ").next().unwrap_or_default();
            head.split(" at ").nth(1).unwrap_or_default().to_owned()
        })
        .collect()
}

fn gnss(id: &str) -> Value {
    json!({ "gnss-id": id })
}

#[test]
fn what_goes_with_a_location_request() {
    let request = |kind: &str, ecid: bool| {
        let mut v = json!({
            "commonIEsRequestLocationInformation": {
                "locationInformationType": kind,
                "triggeredReporting": { "cellChange": true, "reportingDuration": 1 }
            },
            "a-gnss-RequestLocationInformation": {
                "gnss-PositioningInstructions": {
                    "gnss-Methods": { "gnss-ids": "1" },
                    "fineTimeAssistanceMeasReq": false,
                    "adrMeasReq": false,
                    "multiFreqMeasReq": false,
                    "assistanceAvailability": false,
                    "group1": { "ha-GNSS-Req-r15": "true" }
                }
            }
        });
        if ecid {
            v["ecid-RequestLocationInformation"] = json!({ "requestedMeasurements": "1" });
        }
        errors::<lpp::RequestLocationInformationR9IEs>(v)
    };
    assert_eq!(request("locationEstimateRequired", true), [""; 0]);
    assert_eq!(
        request("locationMeasurementsRequired", false),
        [
            "commonIEsRequestLocationInformation.triggeredReporting",
            "a-gnss-RequestLocationInformation.gnss-PositioningInstructions.ha-GNSS-Req-r15",
        ]
    );
}

#[test]
fn a_fine_angle_goes_with_the_coarse_one() {
    let angles = json!({
        "azimuth-fine-r17": 1,
        "elevationList-r17": [{
            "elevation-fine-r17": 1,
            "beamPowerList-r17": [
                { "nr-dl-prs-ResourceID-r17": 0, "nr-dl-prs-RelativePower-r17": 0 },
                { "nr-dl-prs-ResourceID-r17": 1, "nr-dl-prs-RelativePower-r17": 1 }
            ]
        }]
    });
    assert_eq!(
        errors::<lpp::NRTRPBeamAntennaInfoAzimuthElevationR17>(angles),
        [
            "azimuth-r17",
            "azimuth-fine-r17",
            "elevationList-r17[0].elevation-fine-r17",
        ]
    );
}

#[test]
fn integrity_parameters_go_with_bounds() {
    let assistance = json!({
        "group2": { "nr-IntegrityParametersRTD-Info-r18": { "rtd-ErrorCorrelationTime-r18": 0 } }
    });
    assert_eq!(
        errors::<lpp::NRPositionCalculationAssistanceR16>(assistance),
        ["nr-IntegrityParametersRTD-Info-r18"]
    );
}

#[test]
fn periodic_delivery_of_assistance_data() {
    let aod = json!({ "group2": { "nr-PeriodicAssistData-r19": {
        "nr-PeriodicPRU-DL-Info-r18": {
            "deliveryAmount-r18": 1,
            "deliveryInterval-r18": 4
        }
    } } });
    assert_eq!(
        errors::<lpp::NRDLAoDProvideAssistanceDataR16>(aod),
        ["nr-PeriodicAssistData-r19.nr-PeriodicPRU-DL-Info-r18"]
    );

    let tdoa = |calculation: &str| {
        errors::<lpp::NRDLTDOARequestAssistanceDataR16>(json!({
            "nr-AdType-r16": "1",
            "group1": { "nr-PosCalcAssistanceRequest-r17": calculation },
            "group2": { "nr-PeriodicAssistDataReq-r18": {} }
        }))
    };
    assert_eq!(tdoa("0000001"), [""; 0]);
    assert_eq!(tdoa("1"), ["nr-PeriodicAssistDataReq-r18"]);

    let request = json!({ "group1": { "gnss-PeriodicAssistDataReq-r15": {} } });
    assert_eq!(
        errors::<lpp::AGNSSRequestAssistanceData>(request),
        ["gnss-PeriodicAssistDataReq-r15"]
    );
}

#[test]
fn one_earfcn_only_and_the_fine_offset() {
    let cell = json!({
        "physCellId": 1,
        "cpLength": "normal",
        "earfcnRef": 65535,
        "group1": { "earfcnRef-v9a0": 70000 },
        "group4": { "nr-LTE-fineTiming-Offset-r15": 1 }
    });
    assert_eq!(
        errors::<lpp::OTDOAReferenceCellInfo>(cell),
        ["earfcnRef", "nr-LTE-fineTiming-Offset-r15"]
    );
}

#[test]
fn nb_iot_cells_and_the_wideband_ones() {
    let assistance = json!({ "group1": {
        "otdoa-ReferenceCellInfoNB-r14": {},
        "otdoa-NeighbourCellInfoNB-r14": [{ "prsNeighbourCellIndex-r14": 1 }]
    } });
    assert_eq!(
        errors::<lpp::OTDOAProvideAssistanceData>(assistance),
        [
            "otdoa-ReferenceCellInfoNB-r14.physCellIdNB-r14",
            "otdoa-NeighbourCellInfoNB-r14[0].prsNeighbourCellIndex-r14",
            "otdoa-NeighbourCellInfoNB-r14[0].expectedRSTD-r14",
            "otdoa-NeighbourCellInfoNB-r14[0].expectedRSTD-Uncertainty-r14",
            "otdoa-NeighbourCellInfoNB-r14[0].physCellIdNB-r14",
        ]
    );
}

#[test]
fn gnss_requests() {
    let time = json!({
        "gnss-TimeReqPrefList": [gnss("gps")],
        "notOfLeapSecReq": true
    });
    assert_eq!(
        errors::<lpp::GNSSReferenceTimeReq>(time),
        ["gps-TOW-assistReq", "notOfLeapSecReq"]
    );

    let list = |orbit: u8| {
        errors::<lpp::ReqNavListInfo>(json!({
            "svReqList": "0".repeat(64),
            "orbitModelID-PrefList": [orbit]
        }))
    };
    assert_eq!(list(1), [""; 0]);
    assert_eq!(list(2), ["addNavparamReq"]);

    let grid = json!({
        "relativeLocationInfo-r18": { "inside-r18": "upper-left" },
        "verticalGridType-r18": "ground-level"
    });
    assert_eq!(
        errors::<lpp::GNSSLOSNLOSGriddedIndicationsReqR18>(grid),
        ["relativeLocationInfo-r18"]
    );
}

#[test]
fn common_observation_info_goes_with_observations() {
    let data = json!({ "gnss-CommonAssistData": { "group1": {
        "gnss-RTK-CommonObservationInfo-r15": {
            "referenceStationID-r15": { "referenceStationID-r15": 1 },
            "clockSteeringIndicator-r15": 0,
            "externalClockIndicator-r15": 0,
            "smoothingIndicator-r15": "0",
            "smoothingInterval-r15": "000"
        }
    } } });
    assert_eq!(
        errors::<lpp::AGNSSProvideAssistanceData>(data),
        ["gnss-CommonAssistData.gnss-RTK-CommonObservationInfo-r15"]
    );
}

#[test]
fn timing_error_margins_go_with_their_teg_information() {
    let measurements = json!({
        "nr-Multi-RTT-MeasList-r16": [{
            "dl-PRS-ID-r16": 0,
            "nr-UE-RxTxTimeDiff-r16": { "k0-r16": 0 },
            "nr-TimeStamp-r16": {
                "dl-PRS-ID-r16": 0,
                "nr-SFN-r16": 0,
                "nr-Slot-r16": { "scs15-r16": 0 }
            },
            "nr-TimingQuality-r16": {
                "timingQualityValue-r16": 0,
                "timingQualityResolution-r16": "mdot1"
            },
            "group1": { "nr-UE-RxTx-TEG-Info-r17": {
                "case1-r17": { "nr-UE-RxTx-TEG-ID-r17": 0 }
            } }
        }],
        "group2": {
            "nr-UE-RxTEG-TimingErrorMargin-r17": "tc0",
            "nr-UE-RxTxTEG-TimingErrorMargin-r17": "tc0-5"
        }
    });
    assert_eq!(
        errors::<lpp::NRMultiRTTSignalMeasurementInformationR16>(measurements),
        ["nr-UE-RxTEG-TimingErrorMargin-r17"]
    );
}
