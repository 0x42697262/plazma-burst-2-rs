//! The chat filter `censored` (`$HT1lН`, frame2.js:1190–1215) and the
//! list it reads, `bad_words` (`$оpeМH`, frame2.js:1222–1226): the
//! encoded list in `_strings.js`, decoded by `decode` (frame2.js:1158–1173)
//! and split at `|`.
use crate::contact::State;
use alloc::string::String;
use alloc::vec::Vec;

/// `$еТHo`, the encoded list of words the filter hides: each character
/// one code above its own, `;` for the separator.
///
/// Original: `$еТHo`, game/_strings.js
const ENCODED_BAD_WORDS: &str = r#"bipmf;bovt;bti1mf;bti1mft;btipmft;!btt!;g!v!d!l;g/v/d/l;g/v/l;g!v!l;vs!npn;vs!npuif;Btt!Npolfz;Bttgbdf;btti1mf;btti1mf{;bttipmf;bttipmft;bttipm{;bttxjqf;b{{ipmf;cbttufset;Cjbudi;cjudi;cjudift;Cmpx!Kpc;cpggjoh;cvuuipmf;cvuuxjqf;d1dl;d1dlt;d1l;Dbsqfu!Nvodifs;dbxl;dbxlt;Dmju;dout;dou{;dpdl;dpdlifbe;dpdl.ifbe;dpdlt;DpdlTvdlfs;dpdl.tvdlfs;tvdlt!dpdl;tvdlt!qfojt;dvou;dvout;dvou{;ejdl;ejme1;ejme1t;ejmep;ejmept;ejmme1;ejmme1t;epnjobusjdlt;epnjobusjdt;epnjobusjy;fofnb;g!v!d!l;g!v!d!l!f!s;gbh;gbh2u;gbhfu;gbhh2u;gbhhju;gbhhpu;gbhju;gbht;gbh{;gbjh;gbjht;gbsu;gmjqqjoh!uif!cjse;gvdl;gvdlfs;gvdljo;gvdljoh;gvdlt;Gvehf!Qbdlfs;gvl;Gvlbi;Gvlfo;gvlfs;Gvljo;Gvll;Gvllbi;Gvllfo;Gvllfs;Gvlljo;h11l;hbz;hbzcpz;hbzhjsm;hbzt;hbz{;Hpe.ebnofe;i11s;i1bs;i1sf;ifmmt;ipbs;ipps;ippsf;kbdlpgg;kbqt;kfsl.pgg;kjtjn;kjtt;kj{n;kj{{;lopc;lopct;lopc{;lvou;lvout;lvou{;Mftcjbo;Mf{{jbo;Mjqtijut;Mjqtiju{;nbtpdijtu;nbtpljtu;nbttufscbju;nbttuscbju;nbttuscbuf;nbtufscbjufs;nbtufscbuf;nbtufscbuft;Npuib!Gvdlfs;Npuib!Gvlfs;Npuib!Gvllbi;Npuib!Gvllfs;Npuifs!Gvdlfs;Npuifs!Gvlbi;Npuifs!Gvlfs;Npuifs!Gvllbi;Npuifs!Gvllfs;npuifs.gvdlfs;Nvuib!Gvdlfs;Nvuib!Gvlbi;Nvuib!Gvlfs;Nvuib!Gvllbi;Nvuib!Gvllfs;o2hs;obtuu;ojhhfs;ojhvs;ojjhfs;ojjhs;psbgjt;pshbtjn;pshbtn;pshbtvn;psjgbdf;psjgjdf;psjgjtt;qbdlj;qbdljf;qbdlz;qblj;qbljf;qblz;qfdlfs;qfffovt;qfffovttt;qffovt;qfjovt;qfo2t;qfobt;qfojt;qfojt.csfbui;qfovt;qfovvt;Qivd;Qivdl;Qivl;Qivlfs;Qivllfs;qpmbd;qpmbdl;qpmbl;Qppoboj;qs2d;qs2dl;qs2l;qvttf;qvttff;qvttz;qvvlf;qvvlfs;rvffs;rvffst;rvffs{;rxffst;rxffs{;rxfjs;sfdluvn;sfduvn;sfubse;tbejtu;tdbol;tdimpoh;tdsfxjoh;tfnfo;tfy;tfyz;Ti"u;ti2u;ti2ufs;ti2ut;ti2uufs;ti2u{;tiju;tijut;tijuufs;Tijuuz;Tijuz;tiju{;Tizu;Tizuf;Tizuuz;Tizuz;tlbodl;tlbol;tlbolff;tlbolfz;tlbolt;Tlbolz;tmvu;tmvut;Tmvuuz;tmvu{;tpo.pg.b.cjudi;uju;uvse;wb2kjob;wbh2ob;wbhjjob;wbhjob;wbk2ob;wbkjob;wvmmwb;wvmwb;x1q;xi11s;xi1sf;xipsf;ysbufe;c",di;cjudi;cmpxkpc;dmju;bstdimpdi;gvdl;tiju;bttipmf;c"udi;c28di;c2udi;cj,di;cpjpmbt;cvdfub;d1dl;dbxl;dijol;djqb;dmjut;dpdl;dvn;dvou;ejmep;ejstb;fkblvmbuf;gbubtt;gdvl;gvl;gvy1s;ipfs;ipsf;kjtn;lbxl;m4judi;m4j,di;mftcjbo;nbtuvscbuf;nbtufscbu+;nbtufscbu4;npuifsgvdlfs;t/p/c/;npgp;ob{j;ojhhb;ojhhfs;ovutbdl;qivdl;qjnqjt;qvttf;qvttz;tdspuvn;ti"u;tifnbmf;tij,;ti",;tmvu;tnvu;uffut;ujut;cppct;c11ct;uff{;uftujdbm;uftujdmf;ujuu;x11tf;kbdlpgg;xbol;xipbs;xipsf;+ebno;+ezlf;+gvdl+;+tiju+;A%%;bndjl;boetlpub;bstf+;bttsbnnfs;bzjs;cj8di;cjudi+;cpmmpdl+;csfbtut;cvuu.qjsbuf;dbcspo;db{{p;disbb;divk;Dpdl+;dvou+;e5no;ebzhp;efhp;ejdl+;ejlf+;evqb;e{jxlb;fkbdlvmbuf;Flsfn+;Flup;fodvmfs;gbfo;gbh+;gbodvmp;gbooz;gfdft;gfh;Gfmdifs;gjdlfo;Gmjllfs;gpsftljo;Gpu{f;gvulsfu{o;hbz;hppl;hvjfob;i1s;i5y1s;ifmwfuf;ipfs+;ipolfz;Ivfwpo;ivj;jokvo;kj{{;lbolfs+;ljlf;lmppu{bl;lsbvu;lovmmf;lvl;lvltvhfs;Lvsbd;lvsxb;mftcp;nbnippo;nbtuvscbu;njcvo;npolmfjhi;npvmjfxpq;nvjf;nvmllv;nvtdij;ob{jt;ofqftbvsjp;ojhhfs;psptqv;qfstf;qjdlb;qjfsepm;qjnnfm;qjtt;qj{eb;qppoutff;qpso;q1so;qs1o;qsfuffo;!qvub;qvub!;qvup;rbicfi;sbvufocfsh;tdibggfs;tdifjtt;tdimbnqf;tdinvdl;tdsfx;ti"u;tibsnvub;tibsnvuf;tijqbm;tij{;tlsjc{;tlvsxztzo;tqifodufs;tqjd;tqjfsebmbk;tqmpphf;tvlb;uxbu;wjuuv;xjditfs;{bcpvsbi;zpvs!npuifs;zp!npuifs;vs!npuifs;zpvs!npn;zp!npn;vs!npn;sbqf;cjdift;cjdif{;ojhb;tptj;zfcpl;dimfo;timzvyb;tvlb"#;

/// The character `decode` turns into [`SEPARATOR`], `$10M0`.
///
/// Original: `$10M0`, game/_strings.js
const ENCODED_SEPARATOR: u16 = 0x3b;

/// The separator of the decoded list, `$O1pН`.
///
/// Original: `$O1pН`, game/_strings.js
const SEPARATOR: &str = "|";

/// What replaces a hidden word, `$oеНА`.
///
/// Original: `$oеНА`, game/_strings.js
const CENSORED: &str = " [ censored ] ";

/// The global `bad_words` (`$оpeМH`), the words the filter hides, as
/// the script's top level leaves it (frame2.js:1222–1226).
#[derive(Debug, Clone, PartialEq)]
pub struct BadWords(pub Vec<String>);

impl Default for BadWords {
    fn default() -> Self {
        let decoded = decode(ENCODED_BAD_WORDS);
        Self(decoded.split(SEPARATOR).map(String::from).collect())
    }
}

/// Every UTF-16 code of `text` one lower, the encoded separator made
/// `|`; the loop variable is the global `i`, which nothing in the frame
/// reads after this runs at the script's top level.
///
/// Original: `decode`, game/scripts/frame2.js:1158–1173
fn decode(text: &str) -> String {
    let mut decoded: Vec<u16> = Vec::new();
    for unit in text.encode_utf16() {
        if unit == ENCODED_SEPARATOR {
            decoded.extend(SEPARATOR.encode_utf16());
        } else {
            decoded.push(unit.wrapping_sub(1));
        }
    }
    String::from_utf16_lossy(&decoded)
}

/// `text.toLowerCase()` in UTF-16 codes.
fn lower_units(text: &[u16]) -> Vec<u16> {
    String::from_utf16_lossy(text)
        .to_lowercase()
        .encode_utf16()
        .collect()
}

/// `haystack.indexOf(needle)` in UTF-16 codes; `None` for -1.
fn index_of(haystack: &[u16], needle: &[u16]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// `str.substr(start,length)` in UTF-16 codes, both already in range or
/// clamped as `substr` clamps them.
fn substr(text: &[u16], start: usize, length: usize) -> &[u16] {
    let begin = start.min(text.len());
    let end = begin.saturating_add(length).min(text.len());
    text.get(begin..end).unwrap_or_default()
}

/// The text with every word of [`BadWords`] replaced by
/// `" [ censored ] "`, again until none is left, when the setting
/// `censoreship` (`$OOсlM`) is on or `is_forced`; the text as it is
/// otherwise. The parameter is always a text here, so the original's
/// `if(typeof str!=="string") str=str+""` (frame2.js:1192–1193) never
/// applies. The globals `ok2`, `c_i`, `c_str` and `c_i2` keep the loop's
/// state.
///
/// Original: `$HT1lН`, game/scripts/frame2.js:1190–1215
pub fn censored(state: &mut State, text: &str, is_forced: bool) -> String {
    let mut units: Vec<u16> = text.encode_utf16().collect();
    if state.censoreship || is_forced {
        state.ok2 = true;
        while state.ok2 {
            state.ok2 = false;
            state.c_i = Some(0.0);
            let mut word_index = 0_usize;
            while let Some(word) = state.bad_words.0.get(word_index) {
                let word: Vec<u16> = word.encode_utf16().collect();
                let lower = lower_units(&units);
                state.c_str = Some(String::from_utf16_lossy(&lower));
                let found = index_of(&lower, &word);
                state.c_i2 = Some(found.map_or(-1.0, usize_to_number));
                if let Some(position) = found {
                    let rest = units
                        .len()
                        .saturating_sub(position)
                        .saturating_sub(word.len());
                    let mut replaced: Vec<u16> = substr(&units, 0, position).to_vec();
                    replaced.extend(CENSORED.encode_utf16());
                    replaced.extend_from_slice(substr(
                        &units,
                        position.saturating_add(word.len()),
                        rest,
                    ));
                    units = replaced;
                    state.ok2 = true;
                }
                word_index = word_index.saturating_add(1);
                state.c_i = Some(usize_to_number(word_index));
            }
        }
    }
    String::from_utf16_lossy(&units)
}

/// A count as a JavaScript number.
fn usize_to_number(count: usize) -> f64 {
    u32::try_from(count).map_or(f64::MAX, f64::from)
}
