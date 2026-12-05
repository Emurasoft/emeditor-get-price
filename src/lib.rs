use phf::{phf_map, phf_set};
use serde::Serialize;
use worker::{Result, Response, event, Request, Env, Context, Method};

/// Price information with annual and monthly amounts.
#[derive(Clone, Copy, Debug)]
pub struct Price {
    pub annual: &'static str,
    // annual_per_month is annual / 12
    pub annual_per_month: &'static str,
    pub annual_renewal_price: &'static str,
    // annual_renewal_monthly_price is annual_renewal_price / 12
    pub annual_renewal_monthly_price: &'static str,
    pub monthly: &'static str,
    // monthly_per_year is monthly * 12
    pub monthly_per_year: &'static str,
}

const OTHER_CURRENCY_NAME: &str = "Other";

pub static PRICES: phf::Map<&'static str, Price> = phf_map! {
    "USD" => Price {
        annual: "$60",
        annual_per_month: "$5",
        annual_renewal_price: "$45",
        annual_renewal_monthly_price: "$3.75",
        monthly: "$6",
        monthly_per_year: "$72",
    },
    "AUD" => Price {
        annual: "A$90",
        annual_per_month: "A$7.50",
        annual_renewal_price: "A$67.50",
        annual_renewal_monthly_price: "A$5.63",
        monthly: "A$9",
        monthly_per_year: "A$108",
    },
    "BRL" => Price {
        annual: "R$300",
        annual_per_month: "R$25",
        annual_renewal_price: "R$225",
        annual_renewal_monthly_price: "R$18.75",
        monthly: "R$30",
        monthly_per_year: "R$360",
    },
    "CAD" => Price {
        annual: "C$80",
        annual_per_month: "C$6.67",
        annual_renewal_price: "C$60",
        annual_renewal_monthly_price: "C$5",
        monthly: "C$8",
        monthly_per_year: "C$96",
    },
    "CNY" => Price {
        annual: "400元",
        annual_per_month: "33元",
        annual_renewal_price: "300元",
        annual_renewal_monthly_price: "25元",
        monthly: "40元",
        monthly_per_year: "480元",
    },
    "EUR" => Price {
        annual: "€50",
        annual_per_month: "€4.17",
        annual_renewal_price: "€37.50",
        annual_renewal_monthly_price: "€3.13",
        monthly: "€5",
        monthly_per_year: "€60",
    },
    "GBP" => Price {
        annual: "£45",
        annual_per_month: "£3.75",
        annual_renewal_price: "£33.75",
        annual_renewal_monthly_price: "£2.81",
        monthly: "£4.50",
        monthly_per_year: "£54",
    },
    "JPY" => Price {
        annual: "9,000円",
        annual_per_month: "750円",
        annual_renewal_price: "6,750円",
        annual_renewal_monthly_price: "563円",
        monthly: "900円",
        monthly_per_year: "10,800円",
    },
    "KRW" => Price {
        annual: "₩80,000",
        annual_per_month: "₩6,667",
        annual_renewal_price: "₩60,000",
        annual_renewal_monthly_price: "₩5,000",
        monthly: "₩8,000",
        monthly_per_year: "₩96,000",
    },
    "TWD" => Price {
        annual: "NT$1,600",
        annual_per_month: "NT$133",
        annual_renewal_price: "NT$1,200",
        annual_renewal_monthly_price: "NT$100",
        monthly: "NT$160",
        monthly_per_year: "NT$1,920",
    },
    "Other" => Price {
        annual: "60 USD",
        annual_per_month: "5 USD",
        annual_renewal_price: "45 USD",
        annual_renewal_monthly_price: "3.75 USD",
        monthly: "6 USD",
        monthly_per_year: "72 USD",
    },
};

/// Map from Cloudflare CF-IPCountry country code to currency code.
pub static COUNTRY_TO_CURRENCY: phf::Map<&'static str, &'static str> = phf_map! {
    // USD
    "US" => "USD",

    // JPY
    "JP" => "JPY",

    // GBP
    "GB" => "GBP",

    // EUR
    "DE" => "EUR", // Germany
    "FR" => "EUR", // France
    "IT" => "EUR", // Italy
    "ES" => "EUR", // Spain
    "NL" => "EUR", // Netherlands
    "BE" => "EUR", // Belgium
    "AT" => "EUR", // Austria
    "IE" => "EUR", // Ireland
    "PT" => "EUR", // Portugal
    "FI" => "EUR", // Finland
    "GR" => "EUR", // Greece
    "SK" => "EUR", // Slovakia
    "SI" => "EUR", // Slovenia
    "EE" => "EUR", // Estonia
    "LV" => "EUR", // Latvia
    "LT" => "EUR", // Lithuania
    "LU" => "EUR", // Luxembourg
    "CY" => "EUR", // Cyprus
    "MT" => "EUR", // Malta

    // BRL
    "BR" => "BRL",

    // CNY
    "CN" => "CNY",

    // AUD
    "AU" => "AUD",

    // KRW
    "KR" => "KRW",

    // CAD
    "CA" => "CAD",

    // TWD
    "TW" => "TWD",
};

// CORS: allowed origins for emeditor.com properties
const ALLOWED_ORIGINS: phf::Set<&'static str> = phf_set! {
    "https://www.emeditor.com",
    "https://jp.emeditor.com",
    "https://ko.emeditor.com",
    "https://de.emeditor.com",
    "https://zh-cn.emeditor.com",
    "https://zh-tw.emeditor.com",
    "https://ru.emeditor.com",
    "https://emeditor.wpengine.com",
    "https://emeditorde.wpengine.com",
    "https://emeditorjp.wpengine.com",
    "https://emeditorko.wpengine.com",
    "https://emeditorzhcn.wpengine.com",
    "https://emeditorzhtw.wpengine.com",
};

fn normalize_origin(origin: &str) -> &str {
    origin.trim_end_matches('/')
}

/// Check if an origin points to the local machine (localhost or 127.0.0.1).
/// Any port is accepted since local dev servers pick their own port.
fn is_local_origin(origin: &str) -> bool {
    let host_with_port = match origin.strip_prefix("http://") {
        Some(rest) => rest,
        None => match origin.strip_prefix("https://") {
            Some(rest) => rest,
            None => return false,
        },
    };
    let host = match host_with_port.split_once(':') {
        Some((host, _port)) => host,
        None => host_with_port,
    };
    host == "localhost" || host == "127.0.0.1"
}

/// Check if an Origin is allowed for CORS.
fn is_allowed_origin(origin: &str) -> bool {
    if origin.is_empty() {
        return false;
    }
    let norm = normalize_origin(origin);
    ALLOWED_ORIGINS.contains(norm) || is_local_origin(norm)
}

/// Build the response for a CORS preflight (OPTIONS) request, setting headers when allowed.
fn build_options_response(origin: &str) -> Result<Response> {
    let mut res = Response::empty()?.with_status(204);
    if is_allowed_origin(origin) {
        let h = res.headers_mut();
        // Use the request Origin exactly (no wildcard) when allowed
        h.set("Access-Control-Allow-Origin", normalize_origin(origin))?;
        h.set("Vary", "Origin, CF-IPCountry")?;
        h.set("Access-Control-Allow-Methods", "GET, OPTIONS")?;
        h.set("Access-Control-Allow-Headers", "Content-Type")?;
        h.set("Access-Control-Max-Age", "86400")?; // cache preflight for 1 day
    }
    Ok(res)
}

/// Build CORS headers for normal (non-OPTIONS) responses.
/// Mutates the provided response to add CORS headers when allowed.
fn build_get_cors_headers(res: &mut Response, origin: &str) -> Result<()> {
    if is_allowed_origin(origin) {
        let h = res.headers_mut();
        h.set("Access-Control-Allow-Origin", normalize_origin(origin))?;
        h.set("Vary", "Origin, CF-IPCountry")?;
    }
    Ok(())
}

/// Build 405 Method Not Allowed response with appropriate headers.
fn build_method_not_allowed_response(origin: &str) -> Result<Response> {
    let mut res = Response::empty()?.with_status(405);
    {
        let h = res.headers_mut();
        h.set("Allow", "GET, OPTIONS")?;
        if is_allowed_origin(origin) {
            h.set("Access-Control-Allow-Origin", normalize_origin(origin))?;
            h.set("Vary", "Origin, CF-IPCountry")?;
        }
    }
    Ok(res)
}

/// Resolve currency and price for a given two-letter country code (e.g., "US", "JP").
/// Falls back to USD if the country or currency is unmapped.
fn get_currency_and_price(country: &str) -> PriceResponse {
    let currency = COUNTRY_TO_CURRENCY
        .get(country)
        .copied()
        .unwrap_or(OTHER_CURRENCY_NAME);

    let price = PRICES.get(currency).unwrap_or(&PRICES[OTHER_CURRENCY_NAME]);
    
    PriceResponse {
        currency,
        annual: price.annual,
        annual_per_month: price.annual_per_month,
        annual_renewal_price: price.annual_renewal_price,
        annual_renewal_monthly_price: price.annual_renewal_monthly_price,
        monthly: price.monthly,
        monthly_per_year: price.monthly_per_year,
    }
}

#[derive(Serialize)]
struct PriceResponse {
    currency: &'static str,
    annual: &'static str,
    annual_per_month: &'static str,
    annual_renewal_price: &'static str,
    annual_renewal_monthly_price: &'static str,
    monthly: &'static str,
    monthly_per_year: &'static str,
}

#[event(fetch)]
async fn fetch(
    req: Request,
    _env: Env,
    _ctx: Context,
) -> Result<Response> {
    console_error_panic_hook::set_once();

    let method = req.method();
    let headers = req.headers();

    // Resolve CORS origin
    let origin = headers.get("Origin")?.unwrap_or_default();

    if method == Method::Options {
        // Handle CORS preflight
        return build_options_response(origin.as_str());
    }

    // Only GET and OPTIONS is allowed
    if method != Method::Get {
        return build_method_not_allowed_response(origin.as_str());
    }

    // Read Cloudflare's CF-IPCountry header (two-letter country code like "US", "JP").
    let country = headers.get("CF-IPCountry")?.unwrap_or_default();

    // Determine currency and price using helper function.
    let out = get_currency_and_price(country.as_str());

    let mut response = Response::from_json(&out)?;
    build_get_cors_headers(&mut response, origin.as_str())?;

    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_allowed_origin() {
        // Allowed production origins
        assert!(is_allowed_origin("https://www.emeditor.com"));
        assert!(is_allowed_origin("https://jp.emeditor.com"));

        // Local development origins, with or without a port
        assert!(is_allowed_origin("http://localhost"));
        assert!(is_allowed_origin("http://localhost:4321"));
        assert!(is_allowed_origin("http://127.0.0.1"));
        assert!(is_allowed_origin("http://127.0.0.1:8080"));
        assert!(is_allowed_origin("https://localhost:3000"));

        // Origins that only look local
        assert!(!is_allowed_origin(""));
        assert!(!is_allowed_origin("http://localhost.example.com"));
        assert!(!is_allowed_origin("http://127.0.0.1.example.com"));
        assert!(!is_allowed_origin("https://evil-localhost.com"));
        assert!(!is_allowed_origin("http://192.168.1.10:8080"));
    }

    #[test]
    fn test_get_currency_and_price() {
        { // JP
            let res = get_currency_and_price("JP");
            assert_eq!(res.currency, "JPY");
            assert_eq!(res.annual, "9,000円");
            assert_eq!(res.annual_per_month, "750円");
            assert_eq!(res.annual_renewal_price, "6,750円");
            assert_eq!(res.annual_renewal_monthly_price, "563円");
            assert_eq!(res.monthly, "900円");
            assert_eq!(res.monthly_per_year, "10,800円");
        }
        { // Unknown country
            let res = get_currency_and_price("ZZ");
            assert_eq!(res.currency, OTHER_CURRENCY_NAME);
            assert_eq!(res.annual, "60 USD");
            assert_eq!(res.annual_per_month, "5 USD");
            assert_eq!(res.annual_renewal_price, "45 USD");
            assert_eq!(res.annual_renewal_monthly_price, "3.75 USD");
            assert_eq!(res.monthly, "6 USD");
            assert_eq!(res.monthly_per_year, "72 USD");
        }
    }
}
