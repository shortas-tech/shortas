# Tasks

## 1. Country names

- [x] 1.1 Fall back to `Intl.DisplayNames` in `getCountryDisplayName`, add "Hong Kong" and "Macao" to the table, correct `bh` in the name and map tables, and add `es2020.intl` to `tsconfig.json`. Verify with unit tests for `sg`, `hk`, `bh`, `zz`, a code in capitals and a missing `Intl.DisplayNames`, and with `npx tsc --noEmit`.
- [x] 1.2 Check the newly named countries against the world map's names and add missing aliases. Verify with a test that Taiwan, Cyprus and the Falkland Islands find their shapes, and that names already in the table keep theirs.

## 2. Clickstream place

- [x] 2.1 Add a helper that turns a country and location into the shown place, and use it in the Clickstream row. Verify with tests for country and city, empty and "Unknown" location, city only, and neither.
- [x] 2.2 Match the search against the shown place and the country code. Verify with component tests for `germany`, `DE` and `Germany, Ber`, and that searches by address, destination and city still work.

## 3. Top Performing Routes

- [x] 3.1 Move the Clickstream's `Address` component and styles to their own files. Verify that the existing Clickstream tests pass and its rows look the same.
- [x] 3.2 Replace the Domain and Route columns with one linked address, and drop the domain line from the phone layout. Verify with tests for a full address, a missing domain, a missing domain and path, the link target and sorting, and by viewing long addresses at 1440px and 360px without sideways scrolling.

## 4. QR size

- [x] 4.1 Draw at a fixed 1024 × 1024, remove size from the drawing options, scale the logo margin, and make the preview fill its box. Verify with a test that moving the slider does not redraw, and in the browser that the preview stays still from 120px to 512px.
- [x] 4.2 Add the shared export function and use it for Download and Save. Verify with tests that both files have the chosen `width` and `height` and an unchanged `viewBox`, and by scanning a downloaded code at 120px and 512px, with and without a logo.

## 5. QR logo and saving

- [x] 5.1 Load and check the saved logo in the designer, keep its saved URL apart from the displayed one, and disable Save and Download while loading. Verify with tests for a logo that loads, an unchanged logo saved with its original URL, and a late response for another route.
- [x] 5.2 Handle a saved logo that cannot be loaded and a chosen file that cannot be read. Verify with tests for a 404, a network error and a damaged file: the code is drawn, the message shows, and Save is available again after removing or replacing the logo.
- [x] 5.3 Check both upload responses, take the logo's address from the upload URL with a version added, and request the upload by the logo's extension. Verify with tests that a refused logo or image upload shows an error and leaves the settings unwritten, that saving again uploads the logo again, and that the stored URL carries a version.

## 6. Whole path

- [x] 6.1 In the local stack, save a QR code with a logo, leave, and open it again; replace the logo with another of the same type; then open a route whose stored logo is missing. Verify in Chromium that the preview is right each time, and that the short link's `.qr` address returns the saved image at the chosen size.
- [x] 6.2 Run `CI=true npm test` and `npm run build` in `ui/dashboard`. Verify that there are no new failures or warnings.
