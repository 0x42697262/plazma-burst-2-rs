//! The date actions: a level variable takes the time now, or the time of
//! a date written as `year,month,day`, in milliseconds since 1970 as
//! `Date.prototype.getTime` gives them.
//!
//! A date is made in local time: the page's time zone
//! ([`crate::contact::State::local_time_zone`]) moves it by its offset.
use crate::level_variables::{VariableValue, write_variable};
use crate::script_value::string_to_number;
use crate::site::Site;
use crate::trigger::target::TargetValue;
use crate::trigger::variables::{name_of, variable};
use crate::trigger::{Game, Stop};
use alloc::string::String;
use alloc::vec::Vec;
use pb2_js_number::js_floor;

/// The space the date text loses.
const SPACE: &str = " ";

/// The separator of the date's year, month and day.
const DATE_SEPARATOR: &str = ",";

/// Milliseconds in a day.
///
/// Original: ECMA-262 `msPerDay`
const MS_PER_DAY: f64 = 86_400_000.0;

/// The largest time a date holds, in milliseconds either side of 1970.
///
/// Original: ECMA-262 `TimeClip`, 8.64e15
const MAX_TIME: f64 = 8.64e15;

/// The years a two-digit year means: 0 to 99 are 1900 to 1999.
///
/// Original: ECMA-262 `MakeFullYear`
const TWO_DIGIT_YEARS: (f64, f64, f64) = (0.0, 99.0, 1900.0);

/// Months in a year.
const MONTHS: f64 = 12.0;

/// The days of a year before each month, in a common year.
///
/// Original: ECMA-262 `MonthFromTime`
const DAYS_BEFORE_MONTH: [f64; 12] = [
    0.0, 31.0, 59.0, 90.0, 120.0, 151.0, 181.0, 212.0, 243.0, 273.0, 304.0, 334.0,
];

/// The first month after February, which a leap year starts a day later.
const MARCH: usize = 2;

/// The days of a common year, and the year the count starts from.
///
/// Original: ECMA-262 `DayFromYear`
const DAY_FROM_YEAR: (f64, f64) = (365.0, 1970.0);

/// The terms of `DayFromYear`: `floor((y-1969)/4)`, `floor((y-1901)/100)`
/// and `floor((y-1601)/400)`.
///
/// Original: ECMA-262 `DayFromYear`
const LEAP_TERMS: [(f64, f64); 3] = [(1969.0, 4.0), (1901.0, 100.0), (1601.0, 400.0)];

/// The year divisors of a leap year: 4, 100 and 400.
///
/// Original: ECMA-262 `DaysInYear`
const LEAP_DIVISORS: (f64, f64, f64) = (4.0, 100.0, 400.0);

/// Case 393: variable A takes the time now, `new Date().getTime()`, which
/// the game's clock (`getTimer()`, `Date.now()`) gives. A is the value the
/// runner read before the `switch`.
pub(crate) fn set_time_now(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let name = name_of(&targets.0, Site::SetTimeNow)?;
    let now = (game.clock.0)();
    write_variable(
        game.state,
        Site::SetTimeNow,
        name,
        VariableValue::Number(now),
    );
    Ok(())
}

/// `level_variables[B].split(" ").join("").split(",")`: the parts of the
/// date text; a value that is no text has no `split` and throws at
/// `line`.
fn date_parts(value: &VariableValue, line: Site) -> Result<Vec<String>, Stop> {
    let VariableValue::Text(text) = value else {
        return Err(Stop::Thrown(line));
    };
    let joined = text.replace(SPACE, "");
    Ok(joined.split(DATE_SEPARATOR).map(String::from).collect())
}

/// `Number(parts[index])`: a missing part is `undefined`, NaN.
fn part_number(parts: &[String], index: usize) -> f64 {
    parts
        .get(index)
        .map_or(f64::NAN, |part| string_to_number(part))
}

/// `ToIntegerOrInfinity(number)`: NaN is 0, others lose their fraction
/// toward 0, and `-0` is 0.
fn to_integer(number: f64) -> f64 {
    if number.is_nan() {
        return 0.0;
    }
    let truncated = if number < 0.0 {
        -js_floor(-number)
    } else {
        js_floor(number)
    };
    truncated + 0.0
}

/// Whether `year` is a leap year.
fn is_leap(year: f64) -> bool {
    let (four, hundred, four_hundred) = LEAP_DIVISORS;
    year % four == 0.0 && (year % hundred != 0.0 || year % four_hundred == 0.0)
}

/// `DayFromYear(year)`: the day number of the first day of `year`.
fn day_from_year(year: f64) -> f64 {
    let (days, epoch) = DAY_FROM_YEAR;
    let [first, second, third] =
        LEAP_TERMS.map(|(start, divisor)| js_floor((year - start) / divisor));
    days * (year - epoch) + first - second + third
}

/// `MakeDay(year, month, date)`: the day number of the date, NaN where a
/// part is not finite.
///
/// Original: ECMA-262 `MakeDay`
fn make_day(year: f64, month: f64, date: f64) -> f64 {
    if !year.is_finite() || !month.is_finite() || !date.is_finite() {
        return f64::NAN;
    }
    let whole_year = to_integer(year);
    let whole_month = to_integer(month);
    let day_in_month = to_integer(date);
    let full_year = whole_year + js_floor(whole_month / MONTHS);
    if !full_year.is_finite() {
        return f64::NAN;
    }
    let month_in_year = whole_month - js_floor(whole_month / MONTHS) * MONTHS;
    let Some(month_slot) = crate::atom::slot(month_in_year) else {
        return f64::NAN;
    };
    let Some(before) = DAYS_BEFORE_MONTH.get(month_slot) else {
        return f64::NAN;
    };
    let leap_day = if month_slot >= MARCH && is_leap(full_year) {
        1.0
    } else {
        0.0
    };
    day_from_year(full_year) + before + leap_day + day_in_month - 1.0
}

/// `TimeClip(time)`: NaN beyond 8.64e15 milliseconds either side of 1970
/// or not finite, else the whole number of milliseconds, `-0` as 0.
///
/// Original: ECMA-262 `TimeClip`
fn time_clip(time: f64) -> f64 {
    if !time.is_finite() || time.abs() > MAX_TIME {
        return f64::NAN;
    }
    to_integer(time)
}

/// The year a `Date` takes: a year of 0 to 99 (as an integer) is 1900 to
/// 1999; any other year, NaN too, is kept.
fn full_year(year: f64) -> f64 {
    let (lowest, highest, century) = TWO_DIGIT_YEARS;
    if year.is_nan() {
        return year;
    }
    let whole = to_integer(year);
    if (lowest..=highest).contains(&whole) {
        return century + whole;
    }
    year
}

/// `new Date(year, month, day).getTime()` in the time zone `zone`: a year
/// of 0 to 99 is 1900 to 1999; the local date becomes a time by the
/// zone's offset there; a part that is NaN or the date out of range gives
/// NaN.
///
/// Original: ECMA-262 the `Date` constructor, `MakeDate` and `UTC`
#[must_use]
pub(crate) fn date_time(
    zone: &crate::local_time::LocalTimeZone,
    year: f64,
    month: f64,
    day: f64,
) -> f64 {
    let day_number = make_day(full_year(year), month, day);
    let local = if day_number.is_finite() {
        day_number * MS_PER_DAY
    } else {
        f64::NAN
    };
    time_clip(zone.to_utc(local))
}

/// Case 394: variable A takes the time of the date variable B holds,
/// `year,month,day` with the spaces taken out, the month from 0, in the
/// page's local time zone:
/// `new Date(parts[0],parts[1],parts[2]).getTime()`, each part `Number`ed
/// (a missing one NaN). A and B are the values the runner read before the
/// `switch`; B is split once for each part. A value that is no text
/// throws.
pub(crate) fn set_date_time(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let name = name_of(first, Site::SetDateTime)?;
    let date_name = name_of(second, Site::SetDateTime)?;
    let mut numbers = [0.0; 3];
    for (index, number) in numbers.iter_mut().enumerate() {
        let value = variable(game, &date_name, Site::SetDateTime)?;
        let parts = date_parts(&value, Site::SetDateTime)?;
        *number = part_number(&parts, index);
    }
    let [year, month, day] = numbers;
    let time = date_time(&game.state.local_time_zone, year, month, day);
    write_variable(
        game.state,
        Site::SetDateTime,
        name,
        VariableValue::Number(time),
    );
    Ok(())
}
