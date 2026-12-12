use std::sync::OnceLock;

use serde::Deserialize;
use smtpilot_domain::{CodePurpose, Language};

const TEMPLATES_JSON: &str = include_str!("../../../registries/email_templates.json");

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LocalizedTemplate {
    subject: String,
    badge: String,
    title: String,
    greeting: String,
    intro: String,
    code_label: String,
    expiry_text: String,
    cta_label: String,
    #[serde(default)]
    fallback_link_label: String,
    security_note: String,
    footer_note: String,
}

#[derive(Debug, Clone, Deserialize)]
struct BilingualTemplate {
    en: LocalizedTemplate,
    fa: LocalizedTemplate,
}

#[derive(Debug, Clone, Deserialize)]
struct EmailTemplatesBundle {
    verify_email: BilingualTemplate,
    forgot_password: BilingualTemplate,
    change_password: BilingualTemplate,
}

#[derive(Debug, Clone)]
pub struct RenderedEmail {
    pub subject: String,
    pub html: String,
    pub text: String,
}

fn templates_bundle() -> &'static EmailTemplatesBundle {
    static BUNDLE: OnceLock<EmailTemplatesBundle> = OnceLock::new();
    BUNDLE.get_or_init(|| {
        serde_json::from_str(TEMPLATES_JSON)
            .expect("backend/registries/email_templates.json must be valid JSON")
    })
}

fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn render_otp_email(
    purpose: CodePurpose,
    language: Language,
    domain: &str,
    code: &str,
    expiry_minutes: i64,
    action_url: Option<&str>,
) -> RenderedEmail {
    let bundle = templates_bundle();
    let group = match (purpose, action_url.is_some()) {
        (CodePurpose::VerifyEmail, _) => &bundle.verify_email,
        (CodePurpose::ResetPassword, true) => &bundle.forgot_password,
        (CodePurpose::ResetPassword, false) => &bundle.change_password,
        _ => &bundle.verify_email,
    };
    let tpl = match language {
        Language::Fa => &group.fa,
        Language::En => &group.en,
    };

    let (dir, lang_attr, align, font_family) = match language {
        Language::Fa => (
            "rtl",
            "fa",
            "right",
            "Vazirmatn, Tahoma, 'Segoe UI', Arial, sans-serif",
        ),
        Language::En => (
            "ltr",
            "en",
            "left",
            "'Inter', 'Segoe UI', Roboto, Arial, sans-serif",
        ),
    };

    let expiry_line = tpl
        .expiry_text
        .replace("{{minutes}}", &expiry_minutes.to_string());
    let safe_domain = escape_html(domain);
    let safe_code = escape_html(code);
    let safe_badge = escape_html(&tpl.badge);
    let safe_title = escape_html(&tpl.title);
    let safe_greeting = escape_html(&tpl.greeting);
    let safe_intro = escape_html(&tpl.intro);
    let safe_code_label = escape_html(&tpl.code_label);
    let safe_expiry = escape_html(&expiry_line);
    let safe_security = escape_html(&tpl.security_note);
    let safe_footer = escape_html(&tpl.footer_note);

    let is_link_only_reset = purpose == CodePurpose::ResetPassword && action_url.is_some();

    let code_box_html = if is_link_only_reset {
        String::new()
    } else {
        format!(
            r#"<tr>
            <td style="padding:0 28px 20px 28px;">
              <table role="presentation" width="100%" cellspacing="0" cellpadding="0" border="0" style="background-color:#ecfdf5;border:1px dashed #10b981;border-radius:14px;">
                <tr>
                  <td align="center" style="padding:20px 16px;">
                    <div style="font-size:12px;font-weight:700;color:#047857;margin-bottom:8px;">{safe_code_label}</div>
                    <div dir="ltr" style="font-family:'SFMono-Regular',Consolas,'Liberation Mono',Menlo,monospace;font-size:32px;font-weight:800;letter-spacing:8px;color:#064e3b;line-height:1.2;">{safe_code}</div>
                    <div style="margin-top:10px;font-size:12px;color:#065f46;font-weight:600;">{safe_expiry}</div>
                  </td>
                </tr>
              </table>
            </td>
          </tr>"#
        )
    };

    let cta_html = match (action_url, tpl.cta_label.trim().is_empty()) {
        (Some(url), false) => {
            let safe_url = escape_html(url);
            let safe_cta = escape_html(&tpl.cta_label);
            let safe_fallback_label = escape_html(&tpl.fallback_link_label);
            let expiry_badge = if is_link_only_reset {
                format!(
                    r#"<div style="margin-top:12px;font-size:12px;color:#065f46;font-weight:600;">{safe_expiry}</div>"#
                )
            } else {
                String::new()
            };
            let fallback_box = if safe_fallback_label.is_empty() {
                String::new()
            } else {
                format!(
                    r#"<tr>
            <td style="padding:0 28px 20px 28px;text-align:{align};">
              <div style="padding:14px;background-color:#f8fafc;border:1px solid #e2e8f0;border-radius:12px;">
                <div style="font-size:12px;color:#475569;margin-bottom:6px;line-height:1.6;">{safe_fallback_label}</div>
                <a href="{safe_url}" target="_blank" rel="noopener noreferrer" dir="ltr" style="display:block;font-family:'SFMono-Regular',Consolas,'Liberation Mono',Menlo,monospace;font-size:11px;line-height:1.6;color:#059669;word-break:break-all;text-decoration:underline;text-align:left;">{safe_url}</a>
              </div>
            </td>
          </tr>"#
                )
            };
            format!(
                r#"<tr>
                  <td align="center" style="padding: 8px 28px 22px 28px;">
                    <a href="{safe_url}" target="_blank" rel="noopener noreferrer" style="display:inline-block;background-color:#059669;color:#ffffff;text-decoration:none;font-weight:700;font-size:14px;padding:13px 28px;border-radius:10px;">{safe_cta}</a>
                    {expiry_badge}
                  </td>
                </tr>{fallback_box}"#
            )
        }
        _ => String::new(),
    };

    let html = format!(
        r#"<!DOCTYPE html>
<html lang="{lang_attr}" dir="{dir}">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>{safe_title}</title>
</head>
<body style="margin:0;padding:0;background-color:#f1f5f9;font-family:{font_family};color:#0f172a;">
  <table role="presentation" width="100%" cellspacing="0" cellpadding="0" border="0" style="background-color:#f1f5f9;padding:32px 12px;">
    <tr>
      <td align="center">
        <table role="presentation" width="100%" cellspacing="0" cellpadding="0" border="0" style="max-width:560px;background-color:#ffffff;border-radius:16px;overflow:hidden;border:1px solid #e2e8f0;box-shadow:0 8px 24px rgba(15,23,42,0.06);">
          <tr>
            <td style="background:linear-gradient(135deg,#064e3b 0%,#059669 100%);background-color:#065f46;padding:26px 28px;text-align:{align};">
              <table role="presentation" width="100%" cellspacing="0" cellpadding="0" border="0">
                <tr>
                  <td style="text-align:{align};">
                    <div style="font-size:18px;font-weight:800;letter-spacing:0.4px;color:#ffffff;">SMTPilot</div>
                    <div style="display:inline-block;margin-top:8px;padding:4px 10px;border-radius:999px;background-color:rgba(255,255,255,0.16);color:#ecfdf5;font-size:11px;font-weight:700;">{safe_badge}</div>
                  </td>
                </tr>
              </table>
            </td>
          </tr>
          <tr>
            <td style="padding:28px 28px 12px 28px;text-align:{align};">
              <h1 style="margin:0 0 12px 0;font-size:20px;line-height:1.4;font-weight:800;color:#0f172a;">{safe_title}</h1>
              <p style="margin:0 0 8px 0;font-size:14px;line-height:1.7;color:#334155;font-weight:600;">{safe_greeting}</p>
              <p style="margin:0 0 20px 0;font-size:14px;line-height:1.8;color:#475569;">{safe_intro}</p>
            </td>
          </tr>
          {code_box_html}
          {cta_html}
          <tr>
            <td style="padding:0 28px 24px 28px;text-align:{align};">
              <p style="margin:0;padding:12px 14px;background-color:#f8fafc;border-radius:10px;border:1px solid #e2e8f0;font-size:12px;line-height:1.7;color:#64748b;">{safe_security}</p>
            </td>
          </tr>
          <tr>
            <td style="padding:16px 28px;background-color:#f8fafc;border-top:1px solid #e2e8f0;text-align:center;">
              <div style="font-size:12px;color:#64748b;">{safe_footer}</div>
              <div dir="ltr" style="font-size:11px;color:#94a3b8;margin-top:4px;">{safe_domain}</div>
            </td>
          </tr>
        </table>
      </td>
    </tr>
  </table>
</body>
</html>"#
    );

    let text = match action_url {
        Some(url) if is_link_only_reset && !tpl.cta_label.trim().is_empty() => format!(
            "{}\n\n{}\n\n{}\n\n{}: {}\n{}\n\n{}\n— {} ({})",
            tpl.title,
            tpl.intro,
            expiry_line,
            tpl.cta_label,
            url,
            tpl.fallback_link_label,
            tpl.security_note,
            tpl.footer_note,
            domain
        ),
        Some(url) if !tpl.cta_label.trim().is_empty() => format!(
            "{}\n\n{}\n\n{}: {}\n{}\n\n{}: {}\n\n{}\n— {} ({})",
            tpl.title,
            tpl.intro,
            tpl.code_label,
            code,
            expiry_line,
            tpl.cta_label,
            url,
            tpl.security_note,
            tpl.footer_note,
            domain
        ),
        _ => format!(
            "{}\n\n{}\n\n{}: {}\n{}\n\n{}\n— {} ({})",
            tpl.title,
            tpl.intro,
            tpl.code_label,
            code,
            expiry_line,
            tpl.security_note,
            tpl.footer_note,
            domain
        ),
    };

    RenderedEmail {
        subject: tpl.subject.clone(),
        html,
        text,
    }
}

pub fn render_notification_email(
    language: Language,
    domain: &str,
    title: &str,
    body: &str,
) -> RenderedEmail {
    let (dir, lang_attr, align, font_family) = match language {
        Language::Fa => (
            "rtl",
            "fa",
            "right",
            "Vazirmatn, Tahoma, 'Segoe UI', Arial, sans-serif",
        ),
        Language::En => (
            "ltr",
            "en",
            "left",
            "'Inter', 'Segoe UI', Roboto, Arial, sans-serif",
        ),
    };
    let safe_domain = escape_html(domain);
    let safe_title = escape_html(title);
    let safe_body = escape_html(body).replace('\n', "<br/>");
    let html = format!(
        r#"<!DOCTYPE html>
<html lang="{lang_attr}" dir="{dir}">
<head><meta charset="UTF-8" /><meta name="viewport" content="width=device-width,initial-scale=1.0" /></head>
<body style="margin:0;padding:24px;background-color:#f8fafc;font-family:{font_family};color:#0f172a;">
  <table role="presentation" width="100%" cellspacing="0" cellpadding="0" border="0" style="max-width:560px;margin:0 auto;background-color:#ffffff;border:1px solid #e2e8f0;border-radius:16px;overflow:hidden;">
    <tr>
      <td style="padding:20px 28px;background-color:#059669;color:#ffffff;text-align:{align};">
        <div style="font-size:12px;opacity:0.9;margin-bottom:4px;">{safe_domain}</div>
        <div style="font-size:18px;font-weight:700;">{safe_title}</div>
      </td>
    </tr>
    <tr>
      <td style="padding:24px 28px;text-align:{align};font-size:14px;line-height:1.8;color:#334155;">
        {safe_body}
      </td>
    </tr>
  </table>
</body>
</html>"#
    );
    let text = format!("{title}\n\n{body}\n\n— {domain}");
    RenderedEmail {
        subject: title.to_string(),
        html,
        text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_persian_rtl_verify_email_template() {
        let out = render_otp_email(
            CodePurpose::VerifyEmail,
            Language::Fa,
            "servesupport.top",
            "150707",
            10,
            None,
        );
        assert!(out.html.contains(r#"dir="rtl""#));
        assert!(out.html.contains(r#"lang="fa""#));
        assert!(out.html.contains("150707"));
        assert!(out.html.contains("servesupport.top"));
        assert!(out.text.contains("150707"));
        assert!(out.subject.contains("SMTPilot"));
    }

    #[test]
    fn renders_english_ltr_forgot_password_with_cta() {
        let out = render_otp_email(
            CodePurpose::ResetPassword,
            Language::En,
            "servesupport.top",
            "884422",
            10,
            Some("https://servesupport.top/reset-password?email=a%40b.com&code=884422&exp=1900000000&sig=abc"),
        );
        assert!(out.html.contains(r#"dir="ltr""#));
        assert!(out.html.contains(r#"lang="en""#));
        assert!(out.html.contains("Reset Password"));
        assert!(out.html.contains("If the button above does not open"));
        assert!(out
            .html
            .contains("https://servesupport.top/reset-password?email=a%40b.com&amp;code=884422&amp;exp=1900000000&amp;sig=abc"));
        assert!(!out.html.contains("Password reset code"));
        assert!(!out.text.contains("Password reset code"));
    }
}
