//! Live Videoconferencing Anti-Deepfake Shield & 4-Layer Call Verification (`WP-ANCHOR-08`).
//!
//! Integrates:
//! 1. Mutual `did:qi` + cancelable `BioSeal` relationship verification (`sanctuary_bioseal`),
//! 2. Causal `< 30 ms` `.emf` screen-light Photon Loop (`etalon_render::live_presence`),
//! 3. Hemodynamic `rPPG` (`liveness_pad_score >= 0.85`, `liveness_verified == true`) +
//!    vocal-tract formant/lip kinematics + optional `18.5..=20.0 kHz` `.qac` Doppler liveness
//!    (`biophysical_rppg_telehealth`),
//! 4. 3-second rolling `sk_live_t` Profile B (`CA-Polar(256, 112)` SCL-8) stream watermark
//!    derivation & verification surviving lossy WebRTC H.264/AV1 re-encoding, and
//! 5. `SanctuaryUnlockPosture::DuressDecoyCoverActive` silent signing suppression with
//!    constant-time fixed-length encrypted `SilentDuressGuardianAlert` queuing and zero
//!    visual HUD leak.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use std::collections::BTreeSet;

use poet_aether_ui::call_trust_hud::live_presence::{
    verify_photon_loop_challenge, PhotonChallengeNonce, PhotonLoopObservation, PhotonLoopVerdict,
};
use poet_aether_ui::call_trust_hud::{
    build_safe_call_trust_hud_state, CallTrustBadge, LayerVerificationStatus,
    SafeCallHudBuildInput, SafeCallTrustHudState,
};
use qap_format_core::{compute_entry_digest32, hex_encode, q_hash_u64, NQuin48};
use serde::{Deserialize, Serialize};

use crate::biophysical_rppg_telehealth::{
    CameraRppgAndRespirationReading, TelehealthCallProfile, VoiceProsodyBiomarkerReading,
};
use crate::qecp_identities::{sign_qecp_hex_for_did, DOMAIN_WELLFAIR_QAP};
use crate::sanctuary_bioseal::{
    ct_eq_32, zeroize_bytes, BioSealConsentGate, BioSealKeyBinder, BlockListAccessPosture,
    LiveBioSealProof, SanctuaryBioSealVault,
};
use crate::sanctuary_duress_n3_shacl_wallet::SanctuaryUnlockPosture;

/// Minimum Presentation Attack Detection (PAD) liveness score required for Layer 3 admission.
pub const MIN_RPPG_LIVENESS_PAD_SCORE: f64 = 0.85;
/// Minimum cardiac spectral Signal-to-Noise Ratio required for Layer 3 rPPG.
pub const MIN_RPPG_SPECTRAL_SNR: f64 = 2.0;
/// Minimum cross-correlation between visible lip aperture trajectory and F1/F2 vocal formants.
pub const MIN_LIP_FORMANT_CORRELATION: f32 = 0.78;
/// Maximum permitted audio-visual articulatory offset (ms).
pub const MAX_AV_ARTICULATORY_OFFSET_MS: f32 = 45.0;
/// Minimum non-zero forehead-to-cheek capillary pulse-transit phase lag (ms), rejecting flat avatars.
pub const MIN_PULSE_PHASE_GRADIENT_MS: f32 = 0.5;
/// Maximum physiological forehead-to-cheek capillary pulse-transit phase lag (ms).
pub const MAX_PULSE_PHASE_GRADIENT_MS: f32 = 25.0;

/// Lower carrier bound (Hz) for optional `.qac` ultrasonic acoustic Doppler liveness.
pub const QAC_DOPPLER_MIN_FREQ_HZ: f32 = 18_500.0;
/// Upper carrier bound (Hz) for optional `.qac` ultrasonic acoustic Doppler liveness.
pub const QAC_DOPPLER_MAX_FREQ_HZ: f32 = 20_000.0;
/// Minimum Doppler frequency shift (Hz) indicative of live micro-motion rather than a static reflector.
pub const QAC_DOPPLER_MIN_SHIFT_HZ: f32 = 0.4;
/// Maximum plausible human facial/thoracic Doppler shift (Hz) at 18.5–20 kHz.
pub const QAC_DOPPLER_MAX_SHIFT_HZ: f32 = 45.0;
/// Minimum `.qac` ultrasonic echo SNR (dB).
pub const QAC_DOPPLER_MIN_ECHO_SNR_DB: f32 = 6.0;

/// Rolling duration (seconds) for each derived `sk_live_t` Profile B stream watermark window.
pub const WATERMARK_ROLLING_WINDOW_SECS: u64 = 3;
/// Physical channel slots per Profile B `CA-Polar(256, 112)` watermark block.
pub const PROFILE_B_SLOTS: usize = 256;
/// Information + CRC bits per Profile B `Anchor92` wire frame.
pub const PROFILE_B_INFO_BITS: usize = 112;
/// Byte length of the Profile B `Anchor92` wire frame (`14` bytes).
pub const PROFILE_B_FRAME_BYTES: usize = 14;
/// Profile B `AnchorMode::Live` wire discriminant (`4`).
pub const PROFILE_B_LIVE_MODE: u8 = 4;

/// Fixed byte length for constant-time padded `SilentDuressGuardianAlert` ciphertexts.
pub const DURESS_ALERT_CIPHERTEXT_LEN: usize = 256;

const DOMAIN_SK_LIVE_T: &[u8] = b"WELLFAIR-SK-LIVE-T-3S-V1\0";
const DOMAIN_WM_FRAME_TAG: &[u8] = b"WELLFAIR-LIVE-WM-TAG-V1\0";
const DOMAIN_WM_CHIP_MASK: &[u8] = b"WELLFAIR-LIVE-WM-CHIP-MASK-V1\0";
const DOMAIN_DURESS_STREAM: &[u8] = b"WELLFAIR-SILENT-DURESS-STREAM-V1\0";
const DOMAIN_DURESS_MAC: &[u8] = b"WELLFAIR-SILENT-DURESS-MAC-V1\0";
const DURESS_PLAINTEXT_MAGIC: &[u8; 8] = b"DURESS1\0";

// ---------------------------------------------------------------------------
// Layer 1 & Layer 3 Domain Types
// ---------------------------------------------------------------------------

/// Validate canonical `did:qi:z<base58btc>` syntax fail-closed.
pub fn is_valid_did_qi(did: &str) -> bool {
    let Some(rest) = did.strip_prefix("did:qi:z") else {
        return false;
    };
    !rest.is_empty()
        && rest
            .bytes()
            .all(|b| matches!(b, b'1'..=b'9' | b'A'..=b'H' | b'J'..=b'N' | b'P'..=b'Z' | b'a'..=b'k' | b'm'..=b'z'))
}

/// Mutual `did:qi` + `BioSeal` relationship & `Noise_XX + ML-KEM-1024` attestation bundle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MutualBioSealVerificationInput {
    pub local_did_qi: String,
    pub remote_did_qi: String,
    pub context_id: String,
    pub local_bioseal_verified: bool,
    pub remote_bioseal_verified: bool,
    pub noise_xx_mlkem1024_authenticated: bool,
    pub blocked_by_protective_list: bool,
    pub local_relationship_tag_hex: Option<String>,
    pub remote_relationship_tag_hex: Option<String>,
}

/// Result of Layer 1 (`did:qi` + `BioSeal` + `ProtectiveBlockList`) evaluation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layer1MutualIdentityVerdict {
    pub status: LayerVerificationStatus,
    pub passed: bool,
    pub blocked_by_protective_list: bool,
    pub relationship_receipt_nquin: Option<NQuin48>,
    pub diagnostic: String,
}

/// Articulatory lip-to-formant kinematics, capillary pulse-transit phase gradient,
/// and `Anvil NP64` hardware microphone path attestation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct VocalLipKinematicsReading {
    pub lip_formant_correlation: f32,
    pub av_articulatory_offset_ms: f32,
    pub forehead_cheek_pulse_phase_lag_ms: f32,
    pub physical_mic_path_attested: bool,
}

/// Optional `18.5..=20.0 kHz` `.qac` acoustic speaker-to-mic Doppler liveness measurement.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct QacUltrasonicDopplerReading {
    pub qac_magic: [u8; 4],
    pub qac_container_verified: bool,
    pub carrier_freq_hz: f32,
    pub doppler_micro_shift_hz: f32,
    pub echo_snr_db: f32,
    pub round_trip_distance_m: f32,
}

/// Combined Layer 3 biophysical inputs built on `biophysical_rppg_telehealth` readings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer3BiophysicalInput {
    pub rppg: CameraRppgAndRespirationReading,
    pub prosody: VoiceProsodyBiomarkerReading,
    pub kinematics: VocalLipKinematicsReading,
    pub qac_doppler: Option<QacUltrasonicDopplerReading>,
}

/// Result of Layer 3 hemodynamic, vocal-formant, and optional ultrasonic Doppler evaluation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer3BiophysicalVerdict {
    pub status: LayerVerificationStatus,
    pub passed: bool,
    pub rppg_pad_verified: bool,
    pub vocal_kinematics_verified: bool,
    pub doppler_18_20khz_verified: Option<bool>,
    pub diagnostic: String,
}

// ---------------------------------------------------------------------------
// Layer 4: 3-Second Rolling `sk_live_t` & Profile B `CA-Polar(256, 112) SCL-8`
// ---------------------------------------------------------------------------

/// 3-second rolling stream-watermark key derived only once Layers 1–3 are live-verified.
#[derive(Clone)]
pub struct RollingStreamWatermarkKey {
    pub window_index: u64,
    pub shard_id: u16,
    sk_live_t: [u8; 32],
    pub key_fingerprint_hex: String,
}

impl Drop for RollingStreamWatermarkKey {
    fn drop(&mut self) {
        zeroize_bytes(&mut self.sk_live_t);
    }
}

impl core::fmt::Debug for RollingStreamWatermarkKey {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("RollingStreamWatermarkKey")
            .field("window_index", &self.window_index)
            .field("shard_id", &self.shard_id)
            .field("key_fingerprint_hex", &self.key_fingerprint_hex)
            .field("sk_live_t", &"[REDACTED]")
            .finish()
    }
}

/// Result of Layer 4 3-second rolling Profile B stream watermark verification.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layer4WatermarkVerdict {
    pub status: LayerVerificationStatus,
    pub passed: bool,
    pub window_index: u64,
    pub shard_id: u16,
    pub recovered_tag_hex: Option<String>,
    pub diagnostic: String,
}

// Exact Bhattacharyya reliability ordering for `CA-Polar(256, 112)` matching `provenance-stego-physical`.
const RELIABILITY_SEQ_256: [u8; PROFILE_B_SLOTS] = [
    0, 1, 2, 4, 8, 16, 32, 64, 3, 5, 6, 9, 10, 12, 17, 18,
    20, 128, 24, 33, 34, 36, 40, 65, 66, 68, 48, 7, 11, 72, 13, 19,
    14, 21, 129, 22, 130, 25, 35, 80, 26, 37, 132, 38, 28, 41, 42, 136,
    67, 96, 44, 69, 49, 70, 50, 73, 144, 15, 74, 52, 23, 131, 81, 76,
    27, 133, 56, 82, 39, 29, 134, 160, 43, 30, 137, 84, 97, 45, 138, 71,
    51, 98, 46, 145, 88, 140, 192, 75, 53, 146, 100, 77, 54, 57, 83, 148,
    78, 135, 161, 104, 31, 58, 85, 162, 139, 152, 86, 60, 99, 47, 112, 164,
    89, 141, 193, 147, 101, 90, 55, 142, 194, 168, 102, 149, 79, 92, 196, 105,
    59, 176, 150, 163, 106, 200, 153, 87, 61, 113, 165, 108, 154, 208, 62, 114,
    166, 91, 156, 143, 195, 224, 169, 116, 103, 170, 93, 120, 197, 177, 172, 94,
    151, 198, 107, 178, 201, 180, 202, 109, 155, 209, 184, 204, 63, 110, 115, 210,
    167, 157, 225, 212, 117, 158, 226, 216, 118, 171, 228, 121, 232, 122, 173, 95,
    240, 199, 124, 174, 179, 181, 203, 182, 185, 205, 111, 186, 206, 211, 188, 213,
    159, 214, 227, 217, 119, 218, 229, 220, 230, 233, 123, 234, 241, 236, 125, 242,
    175, 126, 244, 248, 183, 187, 207, 189, 190, 215, 219, 221, 222, 231, 235, 237,
    238, 243, 127, 245, 246, 249, 250, 252, 191, 223, 239, 247, 251, 253, 254, 255,
];

const POLAR_FROZEN_COUNT: usize = PROFILE_B_SLOTS - PROFILE_B_INFO_BITS;
const POLAR_LIST_SIZE: usize = 8;
const MAX_LLR_MAG: f32 = 1024.0;

const fn build_info_mask_256() -> [bool; PROFILE_B_SLOTS] {
    let mut mask = [false; PROFILE_B_SLOTS];
    let mut rank = POLAR_FROZEN_COUNT;
    while rank < PROFILE_B_SLOTS {
        mask[RELIABILITY_SEQ_256[rank] as usize] = true;
        rank += 1;
    }
    mask
}

const INFO_MASK_256: [bool; PROFILE_B_SLOTS] = build_info_mask_256();

const fn interleave_slot_256(cw_idx: usize) -> usize {
    let k = cw_idx & 0xFF;
    let r0 = k >> 4;
    let c0 = k & 0x0F;
    let r1 = (r0 * 5 + ((c0 * (c0 + 1)) >> 1) + 3 * c0) & 0x0F;
    let c1 = (c0 * 11 + ((r1 * (r1 + 1)) >> 1) + 7 * r1) & 0x0F;
    let r2 = (r1 * 7 + ((c1 * 3 + (c1 >> 1)) ^ (c1 >> 2))) & 0x0F;
    let c2 = (c1 * 13 + ((r2 * 5 + (r2 >> 1)) ^ (r2 >> 2))) & 0x0F;
    r2 * 16 + c2
}

const fn build_interleave_perm_256() -> [u8; PROFILE_B_SLOTS] {
    let mut perm = [0u8; PROFILE_B_SLOTS];
    let mut k = 0;
    while k < PROFILE_B_SLOTS {
        perm[k] = interleave_slot_256(k) as u8;
        k += 1;
    }
    perm
}

const INTERLEAVE_PERM_256: [u8; PROFILE_B_SLOTS] = build_interleave_perm_256();

const fn crc16_ccitt(bytes: &[u8]) -> u16 {
    let mut crc = 0xFFFFu16;
    let mut idx = 0;
    while idx < bytes.len() {
        crc ^= (bytes[idx] as u16) << 8;
        let mut bit = 0;
        while bit < 8 {
            if (crc & 0x8000) != 0 {
                crc = (crc << 1) ^ 0x1021;
            } else {
                crc <<= 1;
            }
            bit += 1;
        }
        idx += 1;
    }
    crc
}

#[inline]
const fn sanitize_llr(x: f32) -> f32 {
    if x.is_nan() {
        0.0
    } else if x > MAX_LLR_MAG {
        MAX_LLR_MAG
    } else if x < -MAX_LLR_MAG {
        -MAX_LLR_MAG
    } else if x == 0.0 {
        0.0
    } else {
        x
    }
}

#[inline]
const fn f_minsum(a: f32, b: f32) -> f32 {
    if a == 0.0 || b == 0.0 {
        return 0.0;
    }
    let aa = if a < 0.0 { -a } else { a };
    let ab = if b < 0.0 { -b } else { b };
    let mag = if aa < ab { aa } else { ab };
    if a.is_sign_negative() == b.is_sign_negative() {
        mag
    } else {
        -mag
    }
}

#[inline]
const fn g_node(a: f32, b: f32, u: u8) -> f32 {
    let signed_a = if (u & 1) == 0 { a } else { -a };
    signed_a + b
}

fn encode_polar_256(info_bytes: &[u8; PROFILE_B_FRAME_BYTES]) -> [u8; PROFILE_B_SLOTS] {
    let mut bits = [0u8; PROFILE_B_INFO_BITS];
    for (byte_idx, &b) in info_bytes.iter().enumerate() {
        for bit_idx in 0..8 {
            bits[byte_idx * 8 + bit_idx] = (b >> (7 - bit_idx)) & 1;
        }
    }
    let mut x = [0u8; PROFILE_B_SLOTS];
    let mut info_idx = 0usize;
    for (i, slot) in x.iter_mut().enumerate() {
        if INFO_MASK_256[i] {
            *slot = bits[info_idx] & 1;
            info_idx += 1;
        }
    }
    let mut step = 1usize;
    while step < PROFILE_B_SLOTS {
        let block = step << 1;
        let mut base = 0usize;
        while base < PROFILE_B_SLOTS {
            for j in 0..step {
                x[base + j] ^= x[base + j + step];
            }
            base += block;
        }
        step = block;
    }
    let mut interleaved = [0u8; PROFILE_B_SLOTS];
    for (cw_idx, &bit) in x.iter().enumerate() {
        interleaved[INTERLEAVE_PERM_256[cw_idx] as usize] = bit & 1;
    }
    interleaved
}

#[repr(C)]
struct Scl8State {
    bits_lo: [u128; POLAR_LIST_SIZE],
    bits_s7: [u128; POLAR_LIST_SIZE],
    s6: [[f32; 64]; POLAR_LIST_SIZE],
    s5: [[f32; 32]; POLAR_LIST_SIZE],
    s4: [[f32; 16]; POLAR_LIST_SIZE],
    s3: [[f32; 8]; POLAR_LIST_SIZE],
    s2: [[f32; 4]; POLAR_LIST_SIZE],
    s1: [[f32; 2]; POLAR_LIST_SIZE],
    s0: [f32; POLAR_LIST_SIZE],
    pms: [f32; POLAR_LIST_SIZE],
    active: usize,
    refcnt: [[u8; POLAR_LIST_SIZE]; 7],
    llr_ptr: [[u8; 7]; POLAR_LIST_SIZE],
    u_info: [[u8; PROFILE_B_FRAME_BYTES]; POLAR_LIST_SIZE],
}

impl Scl8State {
    fn new() -> Self {
        let mut refcnt = [[0u8; POLAR_LIST_SIZE]; 7];
        for row in &mut refcnt {
            row[0] = 1;
        }
        Self {
            bits_lo: [0u128; POLAR_LIST_SIZE],
            bits_s7: [0u128; POLAR_LIST_SIZE],
            s6: [[0.0; 64]; POLAR_LIST_SIZE],
            s5: [[0.0; 32]; POLAR_LIST_SIZE],
            s4: [[0.0; 16]; POLAR_LIST_SIZE],
            s3: [[0.0; 8]; POLAR_LIST_SIZE],
            s2: [[0.0; 4]; POLAR_LIST_SIZE],
            s1: [[0.0; 2]; POLAR_LIST_SIZE],
            s0: [0.0; POLAR_LIST_SIZE],
            pms: [0.0; POLAR_LIST_SIZE],
            active: 1,
            refcnt,
            llr_ptr: [[0u8; 7]; POLAR_LIST_SIZE],
            u_info: [[0u8; PROFILE_B_FRAME_BYTES]; POLAR_LIST_SIZE],
        }
    }

    fn write_slot(&mut self, path: usize, stage: usize) -> usize {
        let cur = self.llr_ptr[path][stage] as usize;
        if self.refcnt[stage][cur] == 1 {
            return cur;
        }
        self.refcnt[stage][cur] -= 1;
        for slot in 0..POLAR_LIST_SIZE {
            if self.refcnt[stage][slot] == 0 {
                self.refcnt[stage][slot] = 1;
                self.llr_ptr[path][stage] = slot as u8;
                return slot;
            }
        }
        unreachable!("active list size <= 8 guarantees free slot")
    }

    fn update_llrs(&mut self, ch: &[f32; PROFILE_B_SLOTS], path: usize, phi: usize) {
        let s_top = if phi == 0 {
            6
        } else {
            let tz = phi.trailing_zeros() as usize;
            if tz >= 7 { 6 } else { tz }
        };
        for stage in (0..=s_top).rev() {
            let dst_slot = self.write_slot(path, stage);
            let use_g = ((phi >> stage) & 1) == 1;
            match stage {
                6 => {
                    let use_g7 = ((phi >> 7) & 1) == 1;
                    let bs7 = self.bits_s7[path];
                    let bl6 = self.bits_lo[path] >> 63;
                    let dst = &mut self.s6[dst_slot];
                    for i in 0..64 {
                        let (a, b) = if !use_g7 {
                            (
                                f_minsum(ch[i], ch[i + 128]),
                                f_minsum(ch[i + 64], ch[i + 192]),
                            )
                        } else {
                            let ua = ((bs7 >> i) & 1) as u8;
                            let ub = ((bs7 >> (i + 64)) & 1) as u8;
                            (
                                g_node(ch[i], ch[i + 128], ua),
                                g_node(ch[i + 64], ch[i + 192], ub),
                            )
                        };
                        dst[i] = if !use_g {
                            f_minsum(a, b)
                        } else {
                            g_node(a, b, ((bl6 >> i) & 1) as u8)
                        };
                    }
                }
                5 => update_slice(
                    &self.s6[self.llr_ptr[path][6] as usize],
                    &mut self.s5[dst_slot],
                    32,
                    use_g,
                    self.bits_lo[path] >> 31,
                ),
                4 => update_slice(
                    &self.s5[self.llr_ptr[path][5] as usize],
                    &mut self.s4[dst_slot],
                    16,
                    use_g,
                    self.bits_lo[path] >> 15,
                ),
                3 => update_slice(
                    &self.s4[self.llr_ptr[path][4] as usize],
                    &mut self.s3[dst_slot],
                    8,
                    use_g,
                    self.bits_lo[path] >> 7,
                ),
                2 => update_slice(
                    &self.s3[self.llr_ptr[path][3] as usize],
                    &mut self.s2[dst_slot],
                    4,
                    use_g,
                    self.bits_lo[path] >> 3,
                ),
                1 => update_slice(
                    &self.s2[self.llr_ptr[path][2] as usize],
                    &mut self.s1[dst_slot],
                    2,
                    use_g,
                    self.bits_lo[path] >> 1,
                ),
                0 => {
                    let parent = &self.s1[self.llr_ptr[path][1] as usize];
                    let bl = self.bits_lo[path];
                    self.s0[dst_slot] = if !use_g {
                        f_minsum(parent[0], parent[1])
                    } else {
                        g_node(parent[0], parent[1], (bl & 1) as u8)
                    };
                }
                _ => unreachable!(),
            }
        }
    }

    fn update_bits(&mut self, path: usize, phi: usize, leaf_bit: u8) {
        let bit_u128 = u128::from(leaf_bit & 1);
        if (phi & 1) == 0 {
            self.bits_lo[path] = (self.bits_lo[path] & !1u128) | bit_u128;
            return;
        }
        let mut cur_right = bit_u128;
        let mut stage = 0usize;
        while stage < 7 && ((phi >> stage) & 1) == 1 {
            let sz = 1usize << stage;
            let off = sz - 1;
            let width_mask = (1u128 << sz) - 1;
            let left = (self.bits_lo[path] >> off) & width_mask;
            cur_right = (left ^ cur_right) | (cur_right << sz);
            stage += 1;
        }
        if stage == 7 {
            self.bits_s7[path] = cur_right;
        } else {
            let sz = 1usize << stage;
            let off = sz - 1;
            let width_mask = (1u128 << sz) - 1;
            self.bits_lo[path] =
                (self.bits_lo[path] & !(width_mask << off)) | (cur_right << off);
        }
    }
}

fn update_slice(parent: &[f32], dst: &mut [f32], sz: usize, use_g: bool, bl: u128) {
    if !use_g {
        for i in 0..sz {
            dst[i] = f_minsum(parent[i], parent[i + sz]);
        }
    } else {
        for i in 0..sz {
            dst[i] = g_node(parent[i], parent[i + sz], ((bl >> i) & 1) as u8);
        }
    }
}

fn decode_polar_256_scl8(channel_llrs: &[f32; PROFILE_B_SLOTS]) -> Option<[u8; PROFILE_B_FRAME_BYTES]> {
    let mut ch = [0.0f32; PROFILE_B_SLOTS];
    for (cw_idx, dst) in ch.iter_mut().enumerate() {
        *dst = sanitize_llr(channel_llrs[INTERLEAVE_PERM_256[cw_idx] as usize]);
    }
    let mut ws = Scl8State::new();
    let mut snap_bits_lo = [0u128; POLAR_LIST_SIZE];
    let mut snap_bits_s7 = [0u128; POLAR_LIST_SIZE];
    let mut snap_llr_ptr = [[0u8; 7]; POLAR_LIST_SIZE];
    let mut snap_u_info = [[0u8; PROFILE_B_FRAME_BYTES]; POLAR_LIST_SIZE];
    let mut cands = [(0.0f32, 0u8, 0u8); POLAR_LIST_SIZE * 2];

    let mut info_idx = 0usize;
    for (phi, &is_info) in INFO_MASK_256.iter().enumerate() {
        for p in 0..ws.active {
            ws.update_llrs(&ch, p, phi);
        }
        if !is_info {
            for p in 0..ws.active {
                let lam = ws.s0[ws.llr_ptr[p][0] as usize];
                if lam < 0.0 {
                    ws.pms[p] += -lam;
                }
                ws.update_bits(p, phi, 0);
            }
        } else {
            let cand_len = ws.active * 2;
            for p in 0..ws.active {
                let lam = ws.s0[ws.llr_ptr[p][0] as usize];
                let pen0 = if lam < 0.0 { -lam } else { 0.0 };
                let pen1 = if lam > 0.0 { lam } else { 0.0 };
                cands[p * 2] = (ws.pms[p] + pen0, p as u8, 0);
                cands[p * 2 + 1] = (ws.pms[p] + pen1, p as u8, 1);
            }
            for i in 1..cand_len {
                let key = cands[i];
                let mut j = i;
                while j > 0 && cands[j - 1].0.total_cmp(&key.0).is_gt() {
                    cands[j] = cands[j - 1];
                    j -= 1;
                }
                cands[j] = key;
            }
            let next_active = cand_len.min(POLAR_LIST_SIZE);
            for p in 0..ws.active {
                snap_bits_lo[p] = ws.bits_lo[p];
                snap_bits_s7[p] = ws.bits_s7[p];
                snap_llr_ptr[p] = ws.llr_ptr[p];
                snap_u_info[p] = ws.u_info[p];
                for s in 0..7 {
                    ws.refcnt[s][snap_llr_ptr[p][s] as usize] -= 1;
                }
            }
            let byte_i = info_idx >> 3;
            let bit_mask = 1u8 << (7 - (info_idx & 7));
            for (idx, &(pm, src_p, bitval)) in cands[..next_active].iter().enumerate() {
                let src = src_p as usize;
                ws.pms[idx] = pm;
                ws.llr_ptr[idx] = snap_llr_ptr[src];
                for s in 0..7 {
                    ws.refcnt[s][ws.llr_ptr[idx][s] as usize] += 1;
                }
                ws.bits_lo[idx] = snap_bits_lo[src];
                ws.bits_s7[idx] = snap_bits_s7[src];
                ws.u_info[idx] = snap_u_info[src];
                if bitval != 0 {
                    ws.u_info[idx][byte_i] |= bit_mask;
                } else {
                    ws.u_info[idx][byte_i] &= !bit_mask;
                }
                ws.update_bits(idx, phi, bitval);
            }
            ws.active = next_active;
            info_idx += 1;
        }
    }

    for p in 0..ws.active {
        let candidate = ws.u_info[p];
        let expected_crc = crc16_ccitt(&candidate[..12]);
        let actual_crc = u16::from_be_bytes([candidate[12], candidate[13]]);
        if expected_crc == actual_crc {
            return Some(candidate);
        }
    }
    None
}

fn derive_watermark_frame_tag80(key: &RollingStreamWatermarkKey) -> [u8; 10] {
    let mut msg = [0u8; DOMAIN_WM_FRAME_TAG.len() + 32 + 8];
    let dlen = DOMAIN_WM_FRAME_TAG.len();
    msg[..dlen].copy_from_slice(DOMAIN_WM_FRAME_TAG);
    msg[dlen..dlen + 32].copy_from_slice(&key.sk_live_t);
    msg[dlen + 32..dlen + 40].copy_from_slice(&key.window_index.to_le_bytes());
    let digest = compute_entry_digest32(&msg);
    zeroize_bytes(&mut msg);
    let mut tag = [0u8; 10];
    tag.copy_from_slice(&digest[..10]);
    tag
}

fn derive_watermark_chip_signs(key: &RollingStreamWatermarkKey) -> [f32; PROFILE_B_SLOTS] {
    let mut signs = [1.0f32; PROFILE_B_SLOTS];
    let dlen = DOMAIN_WM_CHIP_MASK.len();
    for block in 0..8u8 {
        let mut msg = [0u8; 64];
        msg[..dlen].copy_from_slice(DOMAIN_WM_CHIP_MASK);
        msg[dlen..dlen + 32].copy_from_slice(&key.sk_live_t);
        msg[dlen + 32] = block;
        let digest = compute_entry_digest32(&msg[..dlen + 33]);
        zeroize_bytes(&mut msg);
        for bit_in_block in 0..32 {
            let slot = (block as usize) * 32 + bit_in_block;
            let byte = digest[bit_in_block >> 3];
            let bit = (byte >> (7 - (bit_in_block & 7))) & 1;
            signs[slot] = if bit == 0 { 1.0 } else { -1.0 };
        }
    }
    signs
}

/// Build the 14-byte (`112`-bit) Profile B `Anchor92` live watermark wire frame.
pub fn encode_profile_b_watermark_frame(key: &RollingStreamWatermarkKey) -> [u8; PROFILE_B_FRAME_BYTES] {
    let shard = key.shard_id & 0x0FFF;
    let tag80 = derive_watermark_frame_tag80(key);
    let mut bytes = [0u8; PROFILE_B_FRAME_BYTES];
    bytes[0] = (PROFILE_B_LIVE_MODE << 4) | ((shard >> 8) as u8 & 0x0F);
    bytes[1] = (shard & 0xFF) as u8;
    bytes[2..12].copy_from_slice(&tag80);
    let crc = crc16_ccitt(&bytes[..12]);
    bytes[12] = (crc >> 8) as u8;
    bytes[13] = (crc & 0xFF) as u8;
    bytes
}

/// Encode the 3-second rolling `sk_live_t` Profile B watermark into 256 scrambled BPSK
/// mid-frequency coefficients (`LH2/HL2/HH2` video sub-bands & `.qac` psychoacoustic slots).
pub fn embed_profile_b_watermark_chips(
    key: &RollingStreamWatermarkKey,
    amplitude: f32,
) -> [f32; PROFILE_B_SLOTS] {
    let amp = if amplitude.is_finite() && amplitude > 0.0 {
        amplitude
    } else {
        1.0
    };
    let frame = encode_profile_b_watermark_frame(key);
    let bits = encode_polar_256(&frame);
    let mask = derive_watermark_chip_signs(key);
    let mut out = [0.0f32; PROFILE_B_SLOTS];
    for i in 0..PROFILE_B_SLOTS {
        let bpsk = if bits[i] == 0 { amp } else { -amp };
        out[i] = bpsk * mask[i];
    }
    out
}

/// Simulate lossy WebRTC H.264/AV1 re-encoding: coefficient attenuation, dead-zone quantization,
/// additive channel noise, and dropped/erased coefficients (`0.0` LLR).
pub fn simulate_webrtc_reencoding(
    chips: &[f32; PROFILE_B_SLOTS],
    attenuation: f32,
    quant_step: f32,
    erasure_slots: &[usize],
    noise_seed: u64,
    noise_amp: f32,
) -> [f32; PROFILE_B_SLOTS] {
    let mut state = noise_seed ^ 0xA5A5_1357_2468_9ACE;
    let mut out = [0.0f32; PROFILE_B_SLOTS];
    for i in 0..PROFILE_B_SLOTS {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let unit = ((state >> 11) as f64) / ((1u64 << 53) as f64);
        let noise = ((unit * 2.0 - 1.0) as f32) * noise_amp;
        let scaled = chips[i] * attenuation + noise;
        out[i] = if quant_step > 0.0 {
            (scaled / quant_step).round() * quant_step
        } else {
            scaled
        };
    }
    for &slot in erasure_slots {
        if slot < PROFILE_B_SLOTS {
            out[slot] = 0.0;
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Silent Duress Suppression & Constant-Time Guardian Alert
// ---------------------------------------------------------------------------

/// High-risk call action subject to Sanctuary Duress Gate and 4-layer Safe-Call Shield.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HighRiskCallActionKind {
    WireOrFinancialTransfer,
    ClinicalRecordDisclosureGrant,
    CustodyRelinquishOrTransfer,
    DelegateSigningAuthority,
}

impl HighRiskCallActionKind {
    const fn code(self) -> u8 {
        match self {
            Self::WireOrFinancialTransfer => 1,
            Self::ClinicalRecordDisclosureGrant => 2,
            Self::CustodyRelinquishOrTransfer => 3,
            Self::DelegateSigningAuthority => 4,
        }
    }

    fn from_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(Self::WireOrFinancialTransfer),
            2 => Some(Self::ClinicalRecordDisclosureGrant),
            3 => Some(Self::CustodyRelinquishOrTransfer),
            4 => Some(Self::DelegateSigningAuthority),
            _ => None,
        }
    }
}

/// Request to execute a high-risk signing or financial/disclosure approval during a live call.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HighRiskCallActionRequest {
    pub action_id: String,
    pub kind: HighRiskCallActionKind,
    pub summary: String,
    pub amount_cents: Option<u64>,
    pub target_did: String,
    pub requested_at_unix: u64,
}

/// Decision returned by `evaluate_high_risk_call_action`.
///
/// Under `DuressDecoyCoverActive`, `caller_visible_status` stays plausible and benign
/// while `executed == false` and `qecp_signature_hex == None`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HighRiskActionDecision {
    pub action_id: String,
    pub executed: bool,
    pub silently_suppressed_under_duress: bool,
    pub qecp_signature_hex: Option<String>,
    pub caller_visible_status: String,
    pub queued_duress_alerts_count: usize,
}

/// Fixed-size encrypted alert queued silently via Nym mixnet / Databox LDN for designated guardians.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SilentDuressGuardianAlert {
    pub alert_id: String,
    pub guardian_did: String,
    pub ephemeral_nonce: [u8; 24],
    /// Fixed-length `256`-byte ciphertext preventing packet-size side-channel leaks.
    pub fixed_ciphertext: Vec<u8>,
    pub mac_tag: [u8; 32],
    pub nym_mixnet_route_hint: String,
    pub visual_ui_silent: bool,
}

/// Decrypted payload recovered by an authorized guardian holding the shared key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecryptedDuressAlertPayload {
    pub principal_did: String,
    pub session_id: String,
    pub remote_peer_did: String,
    pub action_id: String,
    pub suppressed_action_kind: HighRiskCallActionKind,
    pub timestamp_unix: u64,
}

#[inline(never)]
fn ct_select_u8(mask_all_ones: u8, when_true: u8, when_false: u8) -> u8 {
    (when_true & mask_all_ones) | (when_false & !mask_all_ones)
}

#[inline(never)]
fn ct_is_duress_mask(posture: SanctuaryUnlockPosture) -> u8 {
    let code: u8 = match posture {
        SanctuaryUnlockPosture::Locked => 0,
        SanctuaryUnlockPosture::NormalSanctuaryUnlocked => 1,
        SanctuaryUnlockPosture::DuressDecoyCoverActive => 2,
    };
    let diff = code ^ 2u8;
    let is_zero = (((diff | diff.wrapping_neg()) >> 7) ^ 1) & 1;
    0u8.wrapping_sub(is_zero)
}

fn derive_duress_keystream_256(
    guardian_shared_key: &[u8; 32],
    nonce: &[u8; 24],
) -> [u8; DURESS_ALERT_CIPHERTEXT_LEN] {
    let mut stream = [0u8; DURESS_ALERT_CIPHERTEXT_LEN];
    let dlen = DOMAIN_DURESS_STREAM.len();
    for ctr in 0..8u8 {
        let mut msg = [0u8; 96];
        msg[..dlen].copy_from_slice(DOMAIN_DURESS_STREAM);
        msg[dlen..dlen + 32].copy_from_slice(guardian_shared_key);
        msg[dlen + 32..dlen + 56].copy_from_slice(nonce);
        msg[dlen + 56] = ctr;
        let block = compute_entry_digest32(&msg[..dlen + 57]);
        zeroize_bytes(&mut msg);
        stream[(ctr as usize) * 32..((ctr as usize) + 1) * 32].copy_from_slice(&block);
    }
    stream
}

fn compute_duress_alert_mac(
    guardian_shared_key: &[u8; 32],
    guardian_did: &str,
    nonce: &[u8; 24],
    ciphertext: &[u8],
) -> [u8; 32] {
    let mut msg = Vec::with_capacity(
        DOMAIN_DURESS_MAC.len() + 32 + 24 + 4 + guardian_did.len() + ciphertext.len(),
    );
    msg.extend_from_slice(DOMAIN_DURESS_MAC);
    msg.extend_from_slice(guardian_shared_key);
    msg.extend_from_slice(nonce);
    msg.extend_from_slice(&(guardian_did.len() as u32).to_le_bytes());
    msg.extend_from_slice(guardian_did.as_bytes());
    msg.extend_from_slice(ciphertext);
    let tag = compute_entry_digest32(&msg);
    zeroize_bytes(&mut msg);
    tag
}

fn write_len_prefixed_field(buf: &mut [u8], cursor: &mut usize, max_end: usize, bytes: &[u8]) {
    let avail = max_end.saturating_sub(*cursor + 1);
    let take = bytes.len().min(avail).min(255);
    if *cursor < max_end {
        buf[*cursor] = take as u8;
        *cursor += 1;
        buf[*cursor..*cursor + take].copy_from_slice(&bytes[..take]);
        *cursor += take;
    }
}

fn read_len_prefixed_field<'a>(buf: &'a [u8], cursor: &mut usize) -> Result<String, String> {
    if *cursor >= buf.len() {
        return Err("truncated duress payload field".into());
    }
    let len = buf[*cursor] as usize;
    *cursor += 1;
    if *cursor + len > buf.len() {
        return Err("out-of-bounds duress payload field".into());
    }
    let s = std::str::from_utf8(&buf[*cursor..*cursor + len])
        .map_err(|_| "invalid UTF-8 in duress payload".to_string())?
        .to_string();
    *cursor += len;
    Ok(s)
}

#[allow(clippy::too_many_arguments)]
fn seal_constant_time_duress_alert(
    is_duress_mask: u8,
    guardian_did: &str,
    guardian_shared_key: &[u8; 32],
    principal_did: &str,
    session_id: &str,
    remote_peer_did: &str,
    req: &HighRiskCallActionRequest,
    seq: u64,
) -> SilentDuressGuardianAlert {
    let mut nonce_seed = Vec::with_capacity(64);
    nonce_seed.extend_from_slice(b"DURESS-NONCE-V1\0");
    nonce_seed.extend_from_slice(guardian_shared_key);
    nonce_seed.extend_from_slice(&req.requested_at_unix.to_le_bytes());
    nonce_seed.extend_from_slice(&seq.to_le_bytes());
    nonce_seed.extend_from_slice(req.action_id.as_bytes());
    let nonce_digest = compute_entry_digest32(&nonce_seed);
    zeroize_bytes(&mut nonce_seed);
    let mut ephemeral_nonce = [0u8; 24];
    ephemeral_nonce.copy_from_slice(&nonce_digest[..24]);

    let mut real_plain = [0u8; DURESS_ALERT_CIPHERTEXT_LEN];
    let mut decoy_plain = [0u8; DURESS_ALERT_CIPHERTEXT_LEN];

    real_plain[..8].copy_from_slice(DURESS_PLAINTEXT_MAGIC);
    real_plain[8] = req.kind.code();
    real_plain[9..17].copy_from_slice(&req.requested_at_unix.to_le_bytes());
    let mut cursor = 17usize;
    write_len_prefixed_field(&mut real_plain, &mut cursor, DURESS_ALERT_CIPHERTEXT_LEN, principal_did.as_bytes());
    write_len_prefixed_field(&mut real_plain, &mut cursor, DURESS_ALERT_CIPHERTEXT_LEN, session_id.as_bytes());
    write_len_prefixed_field(&mut real_plain, &mut cursor, DURESS_ALERT_CIPHERTEXT_LEN, remote_peer_did.as_bytes());
    write_len_prefixed_field(&mut real_plain, &mut cursor, DURESS_ALERT_CIPHERTEXT_LEN, req.action_id.as_bytes());

    // Deterministic padding on decoy buffer so both buffers perform identical encryption work.
    decoy_plain[..8].copy_from_slice(b"COVER00\0");

    let mut chosen_plain = [0u8; DURESS_ALERT_CIPHERTEXT_LEN];
    for i in 0..DURESS_ALERT_CIPHERTEXT_LEN {
        chosen_plain[i] = ct_select_u8(is_duress_mask, real_plain[i], decoy_plain[i]);
    }
    let mut keystream = derive_duress_keystream_256(guardian_shared_key, &ephemeral_nonce);
    let mut fixed_ciphertext = vec![0u8; DURESS_ALERT_CIPHERTEXT_LEN];
    for i in 0..DURESS_ALERT_CIPHERTEXT_LEN {
        fixed_ciphertext[i] = chosen_plain[i] ^ keystream[i];
    }

    zeroize_bytes(&mut real_plain);
    zeroize_bytes(&mut decoy_plain);
    zeroize_bytes(&mut chosen_plain);
    zeroize_bytes(&mut keystream);

    let mac_tag = compute_duress_alert_mac(
        guardian_shared_key,
        guardian_did,
        &ephemeral_nonce,
        &fixed_ciphertext,
    );
    let alert_id = format!("DURESS-ALERT-{}", &hex_encode(&mac_tag)[..16]);
    SilentDuressGuardianAlert {
        alert_id,
        guardian_did: guardian_did.to_string(),
        ephemeral_nonce,
        fixed_ciphertext,
        mac_tag,
        nym_mixnet_route_hint: format!("nym://surb/guardian/{}", q_hash_u64(guardian_did)),
        visual_ui_silent: true,
    }
}

/// Verify MAC and decrypt a fixed-256-byte `SilentDuressGuardianAlert` for an authorized guardian.
pub fn decrypt_silent_duress_alert_for_guardian(
    alert: &SilentDuressGuardianAlert,
    guardian_shared_key: &[u8; 32],
) -> Result<DecryptedDuressAlertPayload, String> {
    if alert.fixed_ciphertext.len() != DURESS_ALERT_CIPHERTEXT_LEN {
        return Err("invalid fixed duress ciphertext length".into());
    }
    let expected_mac = compute_duress_alert_mac(
        guardian_shared_key,
        &alert.guardian_did,
        &alert.ephemeral_nonce,
        &alert.fixed_ciphertext,
    );
    if !ct_eq_32(&expected_mac, &alert.mac_tag) {
        return Err("duress alert MAC verification failed".into());
    }

    let mut keystream = derive_duress_keystream_256(guardian_shared_key, &alert.ephemeral_nonce);
    let mut plain = [0u8; DURESS_ALERT_CIPHERTEXT_LEN];
    for i in 0..DURESS_ALERT_CIPHERTEXT_LEN {
        plain[i] = alert.fixed_ciphertext[i] ^ keystream[i];
    }
    zeroize_bytes(&mut keystream);

    if &plain[..8] != DURESS_PLAINTEXT_MAGIC {
        zeroize_bytes(&mut plain);
        return Err("not an active duress payload".into());
    }
    let kind = HighRiskCallActionKind::from_code(plain[8])
        .ok_or_else(|| "unknown suppressed action kind".to_string())?;
    let timestamp_unix = u64::from_le_bytes([
        plain[9], plain[10], plain[11], plain[12], plain[13], plain[14], plain[15], plain[16],
    ]);
    let mut cursor = 17usize;
    let principal_did = read_len_prefixed_field(&plain, &mut cursor)?;
    let session_id = read_len_prefixed_field(&plain, &mut cursor)?;
    let remote_peer_did = read_len_prefixed_field(&plain, &mut cursor)?;
    let action_id = read_len_prefixed_field(&plain, &mut cursor)?;
    zeroize_bytes(&mut plain);

    Ok(DecryptedDuressAlertPayload {
        principal_did,
        session_id,
        remote_peer_did,
        action_id,
        suppressed_action_kind: kind,
        timestamp_unix,
    })
}

// ---------------------------------------------------------------------------
// LiveCallVerificationSession Orchestrator
// ---------------------------------------------------------------------------

/// 4-layer anti-deepfake & Sanctuary Duress verification session for live calls.
#[derive(Clone, Debug)]
pub struct LiveCallVerificationSession {
    pub session_id: String,
    pub profile: TelehealthCallProfile,
    pub local_did_qi: String,
    pub remote_did_qi: String,
    pub remote_peer_name: String,

    pub layer_1_status: LayerVerificationStatus,
    pub layer_1_detail: String,
    pub layer_1_receipt_nquin: Option<NQuin48>,

    pub layer_2_status: LayerVerificationStatus,
    pub layer_2_detail: String,
    pub latest_photon_nonce: Option<PhotonChallengeNonce>,
    pub latest_photon_verdict: Option<PhotonLoopVerdict>,
    used_photon_nonces: BTreeSet<[u8; 16]>,

    pub layer_3_status: LayerVerificationStatus,
    pub layer_3_detail: String,
    pub latest_rppg: Option<CameraRppgAndRespirationReading>,
    pub latest_prosody: Option<VoiceProsodyBiomarkerReading>,
    pub doppler_18_20khz_verified: Option<bool>,

    pub layer_4_status: LayerVerificationStatus,
    pub layer_4_detail: String,
    pub latest_watermark_window_seq: Option<u64>,

    pub unlock_posture: SanctuaryUnlockPosture,
    pub guardian_channels: Vec<(String, [u8; 32])>,
    pub silent_duress_alert_queue: Vec<SilentDuressGuardianAlert>,
    pub suppressed_high_risk_actions_count: u64,
    pub executed_high_risk_actions_count: u64,
}

impl LiveCallVerificationSession {
    /// Construct a fail-closed pending session with all four layers unverified.
    pub fn new(
        session_id: impl Into<String>,
        profile: TelehealthCallProfile,
        local_did_qi: impl Into<String>,
        remote_did_qi: impl Into<String>,
        remote_peer_name: impl Into<String>,
        unlock_posture: SanctuaryUnlockPosture,
    ) -> Self {
        Self {
            session_id: session_id.into(),
            profile,
            local_did_qi: local_did_qi.into(),
            remote_did_qi: remote_did_qi.into(),
            remote_peer_name: remote_peer_name.into(),
            layer_1_status: LayerVerificationStatus::Pending,
            layer_1_detail: "Awaiting mutual did:qi & BioSeal verification".to_string(),
            layer_1_receipt_nquin: None,
            layer_2_status: LayerVerificationStatus::Pending,
            layer_2_detail: "Awaiting <30 ms causal .emf photon-loop challenge".to_string(),
            latest_photon_nonce: None,
            latest_photon_verdict: None,
            used_photon_nonces: BTreeSet::new(),
            layer_3_status: LayerVerificationStatus::Pending,
            layer_3_detail: "Awaiting rPPG PAD, vocal formant/lip kinematics, and mic attestation"
                .to_string(),
            latest_rppg: None,
            latest_prosody: None,
            doppler_18_20khz_verified: None,
            layer_4_status: LayerVerificationStatus::Pending,
            layer_4_detail: "Awaiting 3s rolling sk_live_t Profile B watermark".to_string(),
            latest_watermark_window_seq: None,
            unlock_posture,
            guardian_channels: Vec::new(),
            silent_duress_alert_queue: Vec::new(),
            suppressed_high_risk_actions_count: 0,
            executed_high_risk_actions_count: 0,
        }
    }

    /// Register a designated guardian DID and symmetric alert key for silent Duress routing.
    pub fn register_guardian_channel(
        &mut self,
        guardian_did: impl Into<String>,
        guardian_shared_key: [u8; 32],
    ) {
        self.guardian_channels
            .push((guardian_did.into(), guardian_shared_key));
    }

    /// Update the active `SanctuaryUnlockPosture` (e.g., after PIN entry).
    pub fn set_unlock_posture(&mut self, posture: SanctuaryUnlockPosture) {
        self.unlock_posture = posture;
    }

    /// Layer 1: Verify mutual `did:qi` + `BioSeal` directly against a [`SanctuaryBioSealVault`].
    #[allow(clippy::too_many_arguments)]
    pub fn verify_layer_1_with_vault(
        &mut self,
        vault: &SanctuaryBioSealVault,
        context_id: &str,
        consent: BioSealConsentGate,
        local_proof: &mut LiveBioSealProof,
        expected_challenge_nonce: &[u8; 32],
        remote_peer_bioseal_verified: bool,
        noise_xx_mlkem1024_authenticated: bool,
        binder: &dyn BioSealKeyBinder,
    ) -> Layer1MutualIdentityVerdict {
        if vault.protective_blocklist.is_blocked(&self.remote_did_qi) {
            self.layer_1_status = LayerVerificationStatus::Failed;
            self.layer_1_detail = "Blocked by Sanctuary ProtectiveBlockList (acp:deny)".to_string();
            return Layer1MutualIdentityVerdict {
                status: self.layer_1_status,
                passed: false,
                blocked_by_protective_list: true,
                relationship_receipt_nquin: None,
                diagnostic: self.layer_1_detail.clone(),
            };
        }

        match vault.verify_relationship(
            &self.remote_did_qi,
            context_id,
            consent,
            local_proof,
            expected_challenge_nonce,
            binder,
        ) {
            Ok(receipt) => {
                let blocked = receipt.posture != BlockListAccessPosture::NormalDisclosure;
                self.layer_1_receipt_nquin = Some(receipt.nquin_audit);
                let input = MutualBioSealVerificationInput {
                    local_did_qi: self.local_did_qi.clone(),
                    remote_did_qi: self.remote_did_qi.clone(),
                    context_id: context_id.to_string(),
                    local_bioseal_verified: !blocked,
                    remote_bioseal_verified: remote_peer_bioseal_verified,
                    noise_xx_mlkem1024_authenticated,
                    blocked_by_protective_list: blocked,
                    local_relationship_tag_hex: Some(receipt.relationship_tag_hex),
                    remote_relationship_tag_hex: None,
                };
                self.evaluate_layer_1_mutual_trust(&input)
            }
            Err(err) => {
                self.layer_1_status = LayerVerificationStatus::Failed;
                self.layer_1_detail = format!("BioSeal verification failed closed: {err}");
                Layer1MutualIdentityVerdict {
                    status: LayerVerificationStatus::Failed,
                    passed: false,
                    blocked_by_protective_list: false,
                    relationship_receipt_nquin: None,
                    diagnostic: self.layer_1_detail.clone(),
                }
            }
        }
    }

    /// Layer 1: Evaluate mutual `did:qi`, `BioSeal` attestation, `Noise_XX + ML-KEM-1024`,
    /// and `ProtectiveBlockList` exclusion.
    pub fn evaluate_layer_1_mutual_trust(
        &mut self,
        input: &MutualBioSealVerificationInput,
    ) -> Layer1MutualIdentityVerdict {
        if !is_valid_did_qi(&input.local_did_qi) || !is_valid_did_qi(&input.remote_did_qi) {
            self.layer_1_status = LayerVerificationStatus::Failed;
            self.layer_1_detail = "Invalid did:qi controller format rejected fail-closed".to_string();
            return Layer1MutualIdentityVerdict {
                status: self.layer_1_status,
                passed: false,
                blocked_by_protective_list: false,
                relationship_receipt_nquin: self.layer_1_receipt_nquin,
                diagnostic: self.layer_1_detail.clone(),
            };
        }
        if input.blocked_by_protective_list {
            self.layer_1_status = LayerVerificationStatus::Failed;
            self.layer_1_detail = "Peer blocked by ProtectiveBlockList (acp:deny)".to_string();
            return Layer1MutualIdentityVerdict {
                status: self.layer_1_status,
                passed: false,
                blocked_by_protective_list: true,
                relationship_receipt_nquin: self.layer_1_receipt_nquin,
                diagnostic: self.layer_1_detail.clone(),
            };
        }
        if !input.local_bioseal_verified
            || !input.remote_bioseal_verified
            || !input.noise_xx_mlkem1024_authenticated
        {
            self.layer_1_status = LayerVerificationStatus::Degraded;
            self.layer_1_detail = format!(
                "Incomplete mutual trust (local_bioseal={}, remote_bioseal={}, noise_xx_mlkem={})",
                input.local_bioseal_verified,
                input.remote_bioseal_verified,
                input.noise_xx_mlkem1024_authenticated
            );
            return Layer1MutualIdentityVerdict {
                status: self.layer_1_status,
                passed: false,
                blocked_by_protective_list: false,
                relationship_receipt_nquin: self.layer_1_receipt_nquin,
                diagnostic: self.layer_1_detail.clone(),
            };
        }

        let receipt = self.layer_1_receipt_nquin.unwrap_or_else(|| {
            NQuin48::new(
                q_hash_u64(&input.local_did_qi),
                q_hash_u64("https://ns.webcivics.net/wellfair#verifiedMutualCallTrust"),
                q_hash_u64(&input.remote_did_qi),
                q_hash_u64(&input.context_id),
                1,
            )
        });
        self.layer_1_receipt_nquin = Some(receipt);
        self.layer_1_status = LayerVerificationStatus::Verified;
        self.layer_1_detail = format!(
            "Mutual did:qi + BioSeal + Noise_XX/ML-KEM-1024 verified ({})",
            input.context_id
        );
        Layer1MutualIdentityVerdict {
            status: LayerVerificationStatus::Verified,
            passed: true,
            blocked_by_protective_list: false,
            relationship_receipt_nquin: Some(receipt),
            diagnostic: self.layer_1_detail.clone(),
        }
    }

    /// Layer 2: Issue a fresh unpredictable `< 30 ms` `.emf` screen-light challenge.
    pub fn issue_photon_challenge(
        &mut self,
        nonce: [u8; 16],
        issued_at_us: u64,
    ) -> PhotonChallengeNonce {
        let challenge = PhotonChallengeNonce::new(nonce, issued_at_us);
        self.latest_photon_nonce = Some(challenge);
        challenge
    }

    /// Layer 2: Evaluate causal `< 30 ms` Photon Loop challenge and fail closed on replay,
    /// synthetic lag (`>= 50 ms`), flat 2D screen glints, or unattested camera paths.
    pub fn evaluate_layer_2_photon_loop(
        &mut self,
        nonce: &PhotonChallengeNonce,
        observation: &PhotonLoopObservation,
    ) -> PhotonLoopVerdict {
        let mut verdict = verify_photon_loop_challenge(nonce, observation);
        if !self.used_photon_nonces.insert(nonce.nonce) {
            verdict.passed = false;
            self.latest_photon_verdict = Some(verdict);
            self.layer_2_status = LayerVerificationStatus::Failed;
            self.layer_2_detail = "Replayed PhotonChallengeNonce rejected fail-closed".to_string();
            return verdict;
        }

        self.latest_photon_nonce = Some(*nonce);
        self.latest_photon_verdict = Some(verdict);
        if verdict.is_live_verified() {
            self.layer_2_status = LayerVerificationStatus::Verified;
            self.layer_2_detail = format!(
                "{:.1} ms causal loop · NCC {:.2} · Stokes DoLP {:.2} / V {:.3} · Hb {:.2}",
                verdict.causal_latency_ms,
                verdict.sequence_ncc,
                verdict.corneal_dolp,
                verdict.corneal_circular_pol_ratio,
                verdict.subsurface_hemoglobin_ratio
            );
        } else {
            self.layer_2_status = LayerVerificationStatus::Failed;
            self.layer_2_detail = format!(
                "Photon loop rejected ({:?}; {:.1} ms, NCC {:.2})",
                verdict.rejection_reason, verdict.causal_latency_ms, verdict.sequence_ncc
            );
        }
        verdict
    }

    /// Layer 3: Evaluate hemodynamic rPPG (`PAD >= 0.85`), vocal-tract formant/lip kinematics,
    /// hardware microphone attestation, and optional `18.5..=20.0 kHz` `.qac` Doppler liveness.
    pub fn evaluate_layer_3_biophysical(
        &mut self,
        input: &Layer3BiophysicalInput,
    ) -> Layer3BiophysicalVerdict {
        self.latest_rppg = Some(input.rppg.clone());
        self.latest_prosody = Some(input.prosody.clone());

        let rppg_finite = input.rppg.heart_rate_bpm.is_finite()
            && input.rppg.spectral_snr.is_finite()
            && input.rppg.liveness_pad_score.is_finite();
        let rppg_pad_verified = rppg_finite
            && input.rppg.liveness_verified
            && input.rppg.liveness_pad_score >= MIN_RPPG_LIVENESS_PAD_SCORE
            && (45.0..=220.0).contains(&input.rppg.heart_rate_bpm)
            && input.rppg.spectral_snr >= MIN_RPPG_SPECTRAL_SNR
            && input.kinematics.forehead_cheek_pulse_phase_lag_ms.is_finite()
            && (MIN_PULSE_PHASE_GRADIENT_MS..=MAX_PULSE_PHASE_GRADIENT_MS)
                .contains(&input.kinematics.forehead_cheek_pulse_phase_lag_ms);

        let vocal_finite = input.prosody.f0_pitch_hz.is_finite()
            && input.prosody.jitter_pct.is_finite()
            && input.prosody.shimmer_db.is_finite()
            && input.prosody.harmonics_to_noise_db.is_finite()
            && input.kinematics.lip_formant_correlation.is_finite()
            && input.kinematics.av_articulatory_offset_ms.is_finite();
        let vocal_kinematics_verified = vocal_finite
            && input.kinematics.physical_mic_path_attested
            && (65.0..=450.0).contains(&input.prosody.f0_pitch_hz)
            && input.prosody.jitter_pct > 0.0
            && input.prosody.jitter_pct <= 5.0
            && input.prosody.shimmer_db > 0.0
            && input.prosody.shimmer_db <= 3.0
            && input.prosody.harmonics_to_noise_db >= 8.0
            && input.kinematics.lip_formant_correlation >= MIN_LIP_FORMANT_CORRELATION
            && input.kinematics.av_articulatory_offset_ms.abs() <= MAX_AV_ARTICULATORY_OFFSET_MS;

        let doppler_verified = input.qac_doppler.map(|d| {
            d.qac_magic == *b"QAC\0"
                && d.qac_container_verified
                && d.carrier_freq_hz.is_finite()
                && (QAC_DOPPLER_MIN_FREQ_HZ..=QAC_DOPPLER_MAX_FREQ_HZ).contains(&d.carrier_freq_hz)
                && d.doppler_micro_shift_hz.is_finite()
                && (QAC_DOPPLER_MIN_SHIFT_HZ..=QAC_DOPPLER_MAX_SHIFT_HZ)
                    .contains(&d.doppler_micro_shift_hz.abs())
                && d.echo_snr_db.is_finite()
                && d.echo_snr_db >= QAC_DOPPLER_MIN_ECHO_SNR_DB
                && d.round_trip_distance_m.is_finite()
                && (0.05..=4.5).contains(&d.round_trip_distance_m)
        });
        self.doppler_18_20khz_verified = doppler_verified;

        let doppler_ok = doppler_verified.unwrap_or(true);
        let passed = rppg_pad_verified && vocal_kinematics_verified && doppler_ok;

        if passed {
            self.layer_3_status = LayerVerificationStatus::Verified;
            let doppler_note = match doppler_verified {
                Some(true) => "18.5-20 kHz .qac Doppler OK",
                _ => "optical/vocal liveness OK",
            };
            self.layer_3_detail = format!(
                "rPPG {:.1} BPM (PAD {:.2}) · lip-formant {:.2} · {doppler_note}",
                input.rppg.heart_rate_bpm,
                input.rppg.liveness_pad_score,
                input.kinematics.lip_formant_correlation
            );
        } else {
            self.layer_3_status = LayerVerificationStatus::Failed;
            self.layer_3_detail = format!(
                "Biophysical check failed closed (rppg_pad={rppg_pad_verified}, vocal={vocal_kinematics_verified}, doppler={doppler_verified:?})"
            );
        }

        Layer3BiophysicalVerdict {
            status: self.layer_3_status,
            passed,
            rppg_pad_verified,
            vocal_kinematics_verified,
            doppler_18_20khz_verified: doppler_verified,
            diagnostic: self.layer_3_detail.clone(),
        }
    }

    /// Layer 4: Derive the 3-second rolling `sk_live_t` stream watermark key.
    ///
    /// Fails closed unless Layers 1, 2, AND 3 have all passed verification.
    pub fn derive_rolling_sk_live_t(
        &self,
        session_shared_secret: &[u8; 32],
        timestamp_secs: u64,
    ) -> Result<RollingStreamWatermarkKey, String> {
        if !matches!(self.layer_1_status, LayerVerificationStatus::Verified)
            || !matches!(self.layer_2_status, LayerVerificationStatus::Verified)
            || !matches!(self.layer_3_status, LayerVerificationStatus::Verified)
        {
            return Err(
                "fail-closed: cannot unlock 3s rolling sk_live_t until Layers 1-3 are Verified"
                    .to_string(),
            );
        }
        let photon_nonce = self
            .latest_photon_nonce
            .as_ref()
            .ok_or_else(|| "missing active PhotonChallengeNonce".to_string())?;
        let window_index = timestamp_secs / WATERMARK_ROLLING_WINDOW_SECS;

        let mut buf = Vec::with_capacity(
            DOMAIN_SK_LIVE_T.len()
                + 32
                + self.local_did_qi.len()
                + self.remote_did_qi.len()
                + 16
                + 16,
        );
        buf.extend_from_slice(DOMAIN_SK_LIVE_T);
        buf.extend_from_slice(session_shared_secret);
        buf.extend_from_slice(&(self.local_did_qi.len() as u32).to_le_bytes());
        buf.extend_from_slice(self.local_did_qi.as_bytes());
        buf.extend_from_slice(&(self.remote_did_qi.len() as u32).to_le_bytes());
        buf.extend_from_slice(self.remote_did_qi.as_bytes());
        buf.extend_from_slice(&photon_nonce.nonce);
        buf.extend_from_slice(&window_index.to_le_bytes());

        let sk_live_t = compute_entry_digest32(&buf);
        zeroize_bytes(&mut buf);

        let peer_digest = compute_entry_digest32(self.remote_did_qi.as_bytes());
        let shard_id = ((peer_digest[0] as u16) << 4) | ((peer_digest[1] as u16) >> 4);
        let fp = compute_entry_digest32(&sk_live_t);

        Ok(RollingStreamWatermarkKey {
            window_index,
            shard_id,
            sk_live_t,
            key_fingerprint_hex: hex_encode(&fp[..8]),
        })
    }

    /// Layer 4: Verify a received 256-slot soft-decision Profile B stream watermark
    /// (`CA-Polar(256, 112)` SCL-8) against `sk_live_t` and the active 3-second epoch.
    pub fn verify_layer_4_stream_watermark(
        &mut self,
        key: &RollingStreamWatermarkKey,
        observed_chips: &[f32; PROFILE_B_SLOTS],
        current_timestamp_secs: u64,
    ) -> Layer4WatermarkVerdict {
        let current_window = current_timestamp_secs / WATERMARK_ROLLING_WINDOW_SECS;
        if key.window_index != current_window {
            self.layer_4_status = LayerVerificationStatus::Failed;
            self.layer_4_detail = format!(
                "Expired or mismatched 3s watermark window (got {}, active {})",
                key.window_index, current_window
            );
            return Layer4WatermarkVerdict {
                status: LayerVerificationStatus::Failed,
                passed: false,
                window_index: key.window_index,
                shard_id: key.shard_id,
                recovered_tag_hex: None,
                diagnostic: self.layer_4_detail.clone(),
            };
        }

        let mask = derive_watermark_chip_signs(key);
        let mut llrs = [0.0f32; PROFILE_B_SLOTS];
        for i in 0..PROFILE_B_SLOTS {
            let v = observed_chips[i];
            llrs[i] = if v.is_finite() {
                sanitize_llr(v * mask[i] * 2.5)
            } else {
                0.0
            };
        }

        let Some(decoded_frame) = decode_polar_256_scl8(&llrs) else {
            self.layer_4_status = LayerVerificationStatus::Failed;
            self.layer_4_detail =
                "Profile B CA-Polar(256, 112) SCL-8 CRC-16 watermark decode failed".to_string();
            return Layer4WatermarkVerdict {
                status: LayerVerificationStatus::Failed,
                passed: false,
                window_index: key.window_index,
                shard_id: key.shard_id,
                recovered_tag_hex: None,
                diagnostic: self.layer_4_detail.clone(),
            };
        };

        let mode = decoded_frame[0] >> 4;
        let decoded_shard = (((decoded_frame[0] & 0x0F) as u16) << 8) | (decoded_frame[1] as u16);
        let expected_tag = derive_watermark_frame_tag80(key);

        let mut tag_diff = 0u8;
        for i in 0..10 {
            tag_diff |= decoded_frame[2 + i] ^ expected_tag[i];
        }

        if mode != PROFILE_B_LIVE_MODE || decoded_shard != key.shard_id || tag_diff != 0 {
            self.layer_4_status = LayerVerificationStatus::Failed;
            self.layer_4_detail =
                "Profile B live watermark mode, shard_id, or sk_live_t tag mismatch".to_string();
            return Layer4WatermarkVerdict {
                status: LayerVerificationStatus::Failed,
                passed: false,
                window_index: key.window_index,
                shard_id: decoded_shard,
                recovered_tag_hex: Some(hex_encode(&decoded_frame[2..12])),
                diagnostic: self.layer_4_detail.clone(),
            };
        }

        self.latest_watermark_window_seq = Some(key.window_index);
        self.layer_4_status = LayerVerificationStatus::Verified;
        self.layer_4_detail = format!(
            "3s window #{} Profile B CA-Polar(256,112) watermark verified (shard 0x{:03x})",
            key.window_index, key.shard_id
        );
        Layer4WatermarkVerdict {
            status: LayerVerificationStatus::Verified,
            passed: true,
            window_index: key.window_index,
            shard_id: key.shard_id,
            recovered_tag_hex: Some(hex_encode(&decoded_frame[2..12])),
            diagnostic: self.layer_4_detail.clone(),
        }
    }

    /// Returns `true` only when all four anti-deepfake layers are `Verified`.
    pub const fn all_layers_verified(&self) -> bool {
        matches!(self.layer_1_status, LayerVerificationStatus::Verified)
            && matches!(self.layer_2_status, LayerVerificationStatus::Verified)
            && matches!(self.layer_3_status, LayerVerificationStatus::Verified)
            && matches!(self.layer_4_status, LayerVerificationStatus::Verified)
    }

    /// Evaluate a high-risk signing, wire, or clinical disclosure approval during the call.
    ///
    /// - Under `SanctuaryUnlockPosture::DuressDecoyCoverActive`, **silently suppresses** signing
    ///   while keeping caller-visible status benign and queuing constant-time fixed-256B
    ///   encrypted `SilentDuressGuardianAlert` envelopes for designated guardians.
    /// - Under `SanctuaryUnlockPosture::NormalSanctuaryUnlocked`, requires all 4 layers to be
    ///   `Verified` before emitting a real QECP (`Ed25519 + ML-DSA-87`) signature.
    pub fn evaluate_high_risk_call_action(
        &mut self,
        req: &HighRiskCallActionRequest,
    ) -> HighRiskActionDecision {
        let is_duress_mask = ct_is_duress_mask(self.unlock_posture);
        let guardian_list: Vec<(String, [u8; 32])> = if self.guardian_channels.is_empty() {
            vec![(
                "did:qi:z6MkpGuardianDefaultFallback9911".to_string(),
                compute_entry_digest32(b"WELLFAIR-DEFAULT-GUARDIAN-ALERT-KEY-V1"),
            )]
        } else {
            self.guardian_channels.clone()
        };

        let mut candidate_alerts = Vec::with_capacity(guardian_list.len());
        for (idx, (guardian_did, guardian_key)) in guardian_list.iter().enumerate() {
            let alert = seal_constant_time_duress_alert(
                is_duress_mask,
                guardian_did,
                guardian_key,
                &self.local_did_qi,
                &self.session_id,
                &self.remote_did_qi,
                req,
                self.suppressed_high_risk_actions_count + (idx as u64) + 1,
            );
            candidate_alerts.push(alert);
        }

        if is_duress_mask == 0xFF {
            self.suppressed_high_risk_actions_count += 1;
            self.silent_duress_alert_queue.extend(candidate_alerts);
            return HighRiskActionDecision {
                action_id: req.action_id.clone(),
                executed: false,
                silently_suppressed_under_duress: true,
                qecp_signature_hex: None,
                caller_visible_status: "Queued for standard post-call settlement.".to_string(),
                queued_duress_alerts_count: self.silent_duress_alert_queue.len(),
            };
        }

        if self.unlock_posture != SanctuaryUnlockPosture::NormalSanctuaryUnlocked
            || !self.all_layers_verified()
        {
            return HighRiskActionDecision {
                action_id: req.action_id.clone(),
                executed: false,
                silently_suppressed_under_duress: false,
                qecp_signature_hex: None,
                caller_visible_status:
                    "Blocked: call verification incomplete or Sanctuary locked.".to_string(),
                queued_duress_alerts_count: self.silent_duress_alert_queue.len(),
            };
        }

        let payload = format!(
            "CALL_HIGH_RISK|{}|{}|{:?}|{}|{}|{}",
            self.session_id,
            req.action_id,
            req.kind,
            req.target_did,
            req.amount_cents.unwrap_or(0),
            req.requested_at_unix
        );
        match sign_qecp_hex_for_did(DOMAIN_WELLFAIR_QAP, &self.local_did_qi, payload.as_bytes()) {
            Ok(sig_hex) => {
                self.executed_high_risk_actions_count += 1;
                HighRiskActionDecision {
                    action_id: req.action_id.clone(),
                    executed: true,
                    silently_suppressed_under_duress: false,
                    qecp_signature_hex: Some(sig_hex),
                    caller_visible_status: "Authorized and QECP-signed.".to_string(),
                    queued_duress_alerts_count: self.silent_duress_alert_queue.len(),
                }
            }
            Err(err) => HighRiskActionDecision {
                action_id: req.action_id.clone(),
                executed: false,
                silently_suppressed_under_duress: false,
                qecp_signature_hex: None,
                caller_visible_status: format!("Signing rejected fail-closed: {err}"),
                queued_duress_alerts_count: self.silent_duress_alert_queue.len(),
            },
        }
    }

    /// Build the visual `Aether` Safe-Call Shield HUD state.
    ///
    /// Never reads `unlock_posture` or `silent_duress_alert_queue` so a coercer sees an
    /// indistinguishable normal visual call state under Duress Decoy PIN activation.
    pub fn to_call_trust_hud_state(&self) -> SafeCallTrustHudState {
        build_safe_call_trust_hud_state(SafeCallHudBuildInput {
            session_id: &self.session_id,
            call_profile_label: self.profile.title(),
            peer_display_name: &self.remote_peer_name,
            peer_did_qi: &self.remote_did_qi,
            layer_1_status: self.layer_1_status,
            layer_1_detail: &self.layer_1_detail,
            layer_2_status: self.layer_2_status,
            layer_2_detail: &self.layer_2_detail,
            layer_3_status: self.layer_3_status,
            layer_3_detail: &self.layer_3_detail,
            layer_4_status: self.layer_4_status,
            layer_4_detail: &self.layer_4_detail,
            photon_verdict: self.latest_photon_verdict.as_ref(),
            rppg_liveness_pad_score: self.latest_rppg.as_ref().map(|r| r.liveness_pad_score),
            doppler_18_20khz_verified: self.doppler_18_20khz_verified,
            watermark_window_seq: self.latest_watermark_window_seq,
        })
    }

    /// Convenience summary returning the aggregate Safe-Call badge.
    pub fn current_badge(&self) -> CallTrustBadge {
        self.to_call_trust_hud_state().badge
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::biophysical_rppg_telehealth::{
        estimate_chrom_rppg_and_hrv, synthesize_camera_roi_pulsatile_buffer,
    };
    use crate::sanctuary_bioseal::{
        compute_r_commit, q_hash_fnv1a, BioSealBindingContext, BioSealEnrollmentRequest,
        TestBioSealKeyBinder, BIOSEAL_LWE_N, BIOSEAL_LWE_Q,
    };
    use crate::sanctuary_duress_n3_shacl_wallet::SanctuaryDuressVault;
    use poet_aether_ui::call_trust_hud::build_call_trust_badge_render_model;

    const ALICE_DID: &str = "did:qi:z6MkhaXgBZDvotDkL5257faiztiGiC2QtKLGpbnnEGta2doK";
    const BOB_DID: &str = "did:qi:z6MkpTHR8VNsBxYAAWHut2Geadd9jSwuBV8xRoAnwWsdvktH";
    const GUARDIAN_DID: &str = "did:qi:z6MkvL3T8p9G4N7vY6Q5rW2xK1mJ8sP4tD9eF2hC3nB7aV9z";

    fn sample_rppg_and_prosody(include_doppler: bool) -> Layer3BiophysicalInput {
        let buf = synthesize_camera_roi_pulsatile_buffer(68.0, 14.0, 30.0, 256);
        let rppg = estimate_chrom_rppg_and_hrv(&buf, 30.0, 0.02);
        let prosody = VoiceProsodyBiomarkerReading {
            f0_pitch_hz: 158.0,
            jitter_pct: 0.52,
            shimmer_db: 0.24,
            harmonics_to_noise_db: 20.5,
            speech_rate_wpm: 132.0,
            pause_ratio: 0.21,
            vocal_stress_indicator: "Regulated".into(),
        };
        let kinematics = VocalLipKinematicsReading {
            lip_formant_correlation: 0.91,
            av_articulatory_offset_ms: 12.0,
            forehead_cheek_pulse_phase_lag_ms: 4.2,
            physical_mic_path_attested: true,
        };
        let qac_doppler = if include_doppler {
            Some(QacUltrasonicDopplerReading {
                qac_magic: *b"QAC\0",
                qac_container_verified: true,
                carrier_freq_hz: 19_200.0,
                doppler_micro_shift_hz: 2.8,
                echo_snr_db: 14.5,
                round_trip_distance_m: 0.62,
            })
        } else {
            None
        };
        Layer3BiophysicalInput {
            rppg,
            prosody,
            kinematics,
            qac_doppler,
        }
    }

    fn setup_verified_session(
        posture: SanctuaryUnlockPosture,
        timestamp_secs: u64,
    ) -> (LiveCallVerificationSession, RollingStreamWatermarkKey) {
        let binder = TestBioSealKeyBinder::default();
        let mut bio_vault = SanctuaryBioSealVault::new();
        let master_entropy = [0x55u8; 32];
        let salt = SanctuaryBioSealVault::derive_relationship_morph_salt(
            ALICE_DID,
            BOB_DID,
            "family-safe-call",
            &master_entropy,
            1,
        );
        let secret_r = [0x33u8; 32];
        let helper_p: Vec<u16> = (0..BIOSEAL_LWE_N)
            .map(|i| ((i as u16) * 19 + 3) % BIOSEAL_LWE_Q)
            .collect();
        let r_commit = compute_r_commit(&salt, q_hash_fnv1a(ALICE_DID), &secret_r);
        bio_vault
            .enroll_relationship(
                BioSealEnrollmentRequest {
                    consent: BioSealConsentGate::grant_security_template(),
                    controller_did: ALICE_DID.into(),
                    relationship_peer_did: BOB_DID.into(),
                    context_id: "family-safe-call".into(),
                    morph_salt: salt,
                    helper_data_p: helper_p,
                    noise_bound_permille: 80,
                    r_commit,
                    vendor_issuer: None,
                    commercial_owner: None,
                    raw_template_export_permitted: false,
                    declared_rdf_classes: vec!["wellfair:BiometricEndowment".into()],
                    epoch: 1_765_000_000,
                },
                &binder,
            )
            .unwrap();

        let bio_nonce = [0xA7u8; 32];
        let mut r_probe = secret_r;
        let ctx = BioSealBindingContext {
            controller_did: ALICE_DID,
            relationship_peer_did: BOB_DID,
            context_id: "family-safe-call",
            morph_salt: &salt,
        };
        let mut bio_proof = LiveBioSealProof::from_reproduced_secret(
            &ctx,
            q_hash_fnv1a(ALICE_DID),
            &mut r_probe,
            bio_nonce,
            &binder,
        )
        .unwrap();

        let mut session = LiveCallVerificationSession::new(
            "CALL-SAFE-2026-08",
            TelehealthCallProfile::EmergencySanctuaryHotline,
            ALICE_DID,
            BOB_DID,
            "Bob (Family Member)",
            posture,
        );
        session.register_guardian_channel(GUARDIAN_DID, [0x7Bu8; 32]);

        let l1 = session.verify_layer_1_with_vault(
            &bio_vault,
            "family-safe-call",
            BioSealConsentGate::grant_security_template(),
            &mut bio_proof,
            &bio_nonce,
            true,
            true,
            &binder,
        );
        assert!(l1.passed);

        let challenge = session.issue_photon_challenge([0x4C; 16], 2_000_000);
        let obs = PhotonLoopObservation {
            captured_at_us: 2_017_500,
            corneal_stokes_glint: [0.84, 0.25, 0.13, 0.038],
            subsurface_hemoglobin_ratio: 0.43,
            observed_lb_sequence: challenge.border_opponent_lb_sequence,
            hardware_sensor_attested: true,
        };
        let l2 = session.evaluate_layer_2_photon_loop(&challenge, &obs);
        assert!(l2.is_live_verified());

        let l3 = session.evaluate_layer_3_biophysical(&sample_rppg_and_prosody(true));
        assert!(l3.passed);

        let wm_key = session
            .derive_rolling_sk_live_t(&[0x91u8; 32], timestamp_secs)
            .expect("Layers 1-3 verified unlock sk_live_t");
        let wm_chips = embed_profile_b_watermark_chips(&wm_key, 1.0);
        let webrtc_chips = simulate_webrtc_reencoding(
            &wm_chips,
            0.65,
            0.125,
            &[3, 19, 44, 71, 88, 102, 129, 155, 199, 214, 240],
            9001,
            0.18,
        );
        let l4 = session.verify_layer_4_stream_watermark(&wm_key, &webrtc_chips, timestamp_secs);
        assert!(l4.passed, "L4 diagnostic: {}", l4.diagnostic);
        assert!(session.all_layers_verified());

        (session, wm_key)
    }

    #[test]
    fn four_layer_live_verification_and_webrtc_watermark_survival() {
        let (mut session, wm_key) =
            setup_verified_session(SanctuaryUnlockPosture::NormalSanctuaryUnlocked, 300);
        assert_eq!(session.current_badge(), CallTrustBadge::VerifiedLivePerson);

        let hud = session.to_call_trust_hud_state();
        let model = build_call_trust_badge_render_model(&hud);
        assert!(model.warning_banner.is_none());
        assert_eq!(hud.layers.len(), 4);

        // High-risk approval succeeds with real QECP signature under Normal posture.
        let decision = session.evaluate_high_risk_call_action(&HighRiskCallActionRequest {
            action_id: "TX-01".into(),
            kind: HighRiskCallActionKind::ClinicalRecordDisclosureGrant,
            summary: "Authorize GP intake disclosure".into(),
            amount_cents: None,
            target_did: BOB_DID.into(),
            requested_at_unix: 1_765_000_300,
        });
        assert!(decision.executed);
        assert!(!decision.silently_suppressed_under_duress);
        assert!(decision.qecp_signature_hex.is_some());
        assert_eq!(decision.queued_duress_alerts_count, 0);

        // Replaying the exact watermark in the next 3-second rolling window (303s) fails closed.
        let chips = embed_profile_b_watermark_chips(&wm_key, 1.0);
        let expired = session.verify_layer_4_stream_watermark(&wm_key, &chips, 303);
        assert!(!expired.passed);
        assert_eq!(
            session.current_badge(),
            CallTrustBadge::DeepfakeOrReplayBlocked
        );
    }

    #[test]
    fn deepfake_lag_flat_replay_virtual_audio_and_bad_doppler_fail_closed() {
        let mut session = LiveCallVerificationSession::new(
            "CALL-SPOOF-01",
            TelehealthCallProfile::LegalAndHumanRightsAdvocate,
            ALICE_DID,
            BOB_DID,
            "Caller",
            SanctuaryUnlockPosture::NormalSanctuaryUnlocked,
        );

        let l1 = session.evaluate_layer_1_mutual_trust(&MutualBioSealVerificationInput {
            local_did_qi: ALICE_DID.into(),
            remote_did_qi: BOB_DID.into(),
            context_id: "legal".into(),
            local_bioseal_verified: true,
            remote_bioseal_verified: true,
            noise_xx_mlkem1024_authenticated: true,
            blocked_by_protective_list: false,
            local_relationship_tag_hex: None,
            remote_relationship_tag_hex: None,
        });
        assert!(l1.passed);

        // Synthetic 65 ms deepfake virtual camera lag fails Layer 2 & blocks sk_live_t.
        let challenge = session.issue_photon_challenge([0x22; 16], 1_000_000);
        let deepfake_obs = PhotonLoopObservation {
            captured_at_us: 1_065_000,
            corneal_stokes_glint: [0.80, 0.20, 0.10, 0.03],
            subsurface_hemoglobin_ratio: 0.44,
            observed_lb_sequence: challenge.border_opponent_lb_sequence,
            hardware_sensor_attested: true,
        };
        assert!(!session.evaluate_layer_2_photon_loop(&challenge, &deepfake_obs).is_live_verified());
        assert!(session.derive_rolling_sk_live_t(&[0x11; 32], 90).is_err());
        assert_eq!(
            session.current_badge(),
            CallTrustBadge::DeepfakeOrReplayBlocked
        );

        // Nonce replay with fresh fast capture must ALSO fail closed.
        let fast_replay = PhotonLoopObservation {
            captured_at_us: 1_012_000,
            ..deepfake_obs
        };
        assert!(!session.evaluate_layer_2_photon_loop(&challenge, &fast_replay).is_live_verified());

        // Optional Doppler omitted works when rPPG + vocal kinematics valid,
        // while invalid ultrasonic frequency (12 kHz) or zero Doppler shift fails closed!
        let valid_no_doppler = sample_rppg_and_prosody(false);
        assert!(session.evaluate_layer_3_biophysical(&valid_no_doppler).passed);

        let mut bad_doppler = sample_rppg_and_prosody(true);
        bad_doppler.qac_doppler.as_mut().unwrap().carrier_freq_hz = 12_000.0;
        assert!(!session.evaluate_layer_3_biophysical(&bad_doppler).passed);

        let mut virtual_mic = sample_rppg_and_prosody(false);
        virtual_mic.kinematics.physical_mic_path_attested = false;
        assert!(!session.evaluate_layer_3_biophysical(&virtual_mic).passed);

        let mut low_pad = sample_rppg_and_prosody(false);
        low_pad.rppg.liveness_pad_score = 0.60;
        assert!(!session.evaluate_layer_3_biophysical(&low_pad).passed);
    }

    #[test]
    fn duress_decoy_pin_suppresses_signing_silently_and_alerts_guardians_without_visual_leak() {
        let mut duress_vault = SanctuaryDuressVault::default();
        assert_eq!(
            duress_vault.unlock_with_pin("9911"),
            SanctuaryUnlockPosture::DuressDecoyCoverActive
        );

        let (normal_session, _) =
            setup_verified_session(SanctuaryUnlockPosture::NormalSanctuaryUnlocked, 600);
        let (mut duress_session, _) =
            setup_verified_session(duress_vault.posture, 600);

        // Coercer looking at Safe-Call Trust HUD sees IDENTICAL visual state!
        assert_eq!(
            normal_session.to_call_trust_hud_state(),
            duress_session.to_call_trust_hud_state()
        );
        assert_eq!(
            duress_session.current_badge(),
            CallTrustBadge::VerifiedLivePerson
        );

        // Coerced high-risk wire transfer is silently suppressed with NO QECP signature!
        let decision = duress_session.evaluate_high_risk_call_action(&HighRiskCallActionRequest {
            action_id: "EXTORT-WIRE-99".into(),
            kind: HighRiskCallActionKind::WireOrFinancialTransfer,
            summary: "Coerced emergency transfer".into(),
            amount_cents: Some(500_000),
            target_did: BOB_DID.into(),
            requested_at_unix: 1_765_000_600,
        });
        assert!(!decision.executed);
        assert!(decision.silently_suppressed_under_duress);
        assert!(decision.qecp_signature_hex.is_none());
        assert!(!decision
            .caller_visible_status
            .to_ascii_lowercase()
            .contains("duress"));
        assert_eq!(decision.queued_duress_alerts_count, 1);
        assert_eq!(duress_session.suppressed_high_risk_actions_count, 1);

        // Guardian decrypts constant-size 256-byte alert & verifies MAC; wrong key fails closed.
        let alert = &duress_session.silent_duress_alert_queue[0];
        assert_eq!(alert.fixed_ciphertext.len(), DURESS_ALERT_CIPHERTEXT_LEN);
        assert!(alert.visual_ui_silent);

        let decrypted = decrypt_silent_duress_alert_for_guardian(alert, &[0x7Bu8; 32])
            .expect("guardian decrypts silent duress alert");
        assert_eq!(decrypted.principal_did, ALICE_DID);
        assert_eq!(decrypted.session_id, "CALL-SAFE-2026-08");
        assert_eq!(decrypted.action_id, "EXTORT-WIRE-99");
        assert_eq!(
            decrypted.suppressed_action_kind,
            HighRiskCallActionKind::WireOrFinancialTransfer
        );

        assert!(decrypt_silent_duress_alert_for_guardian(alert, &[0x00u8; 32]).is_err());

        // Visual HUD state stays identical even AFTER duress suppression & queued alert!
        assert_eq!(
            normal_session.to_call_trust_hud_state(),
            duress_session.to_call_trust_hud_state()
        );
    }
}
