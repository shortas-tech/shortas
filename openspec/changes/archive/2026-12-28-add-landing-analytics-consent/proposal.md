# Proposal

## Why

We want to know where visitors of the landing page come from and how many go on to sign up. Google Analytics answers that, but in the EU it may only run after the visitor agrees.

## What Changes

- Add Google Analytics to the landing page, and only there. The dashboard, admin panel, guide and policy pages get none.
- Add a consent banner with equal "Accept" and "Reject" choices. Nothing is requested from Google before "Accept".
- Add "Cookie settings" to the footer, so visitors can change their mind.
- Turn both on per environment with a measurement ID. Without one there is no banner and no Google Analytics.
- Name Google Analytics in the privacy and cookie policies.
- Redirect `www.` to the main address, so a visitor is asked only once.

Not included: advertising cookies or pixels, a paid consent tool, measuring in the dashboard, and linking a finished sign-up to its campaign. Sign-ups can be counted in our own database.

Depends on `add-legal-pages-and-terms`, which adds the policy pages the banner links to.

## Capabilities

### New Capabilities

- `analytics-consent`: asking landing page visitors for consent, remembering and changing it, and what is measured once it is given.

### Modified Capabilities

- `landing-page`: the site has one address, and `www.` leads to it.

## Impact

- **Landing page**: the banner, the loading of Google Analytics, a footer control, and a runtime setting in `env.js`.
- **Policies**: new text in the privacy and cookie policies.
- **Deployment**: `REACT_APP_GA_MEASUREMENT_ID` in Terraform and the Compose files, and a redirect in the CloudFront function.
- **Template**: there is no Google Analytics property yet. The example files use `G-XXXXXXXXXX`, which counts as not configured.
- **Needed from the owner before turning it on**: a Google Analytics property, its measurement ID, and Google's data processing terms accepted in that account.
