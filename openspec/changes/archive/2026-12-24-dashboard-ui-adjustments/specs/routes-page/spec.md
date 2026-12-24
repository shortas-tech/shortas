# Spec Delta

## ADDED Requirements

### Requirement: QR size changes the result, not the preview
Changing the size in the QR designer SHALL NOT change the size, position or drawing of the preview. The chosen size SHALL be shown in pixels, and SHALL be the width and height of the downloaded and the saved file. That file SHALL otherwise look the same as the preview.

#### Scenario: Moving the slider
- **WHEN** a member moves the size from 120px to 512px
- **THEN** the shown size follows, and the code in the preview neither moves, resizes nor flickers

#### Scenario: Download
- **WHEN** the member chooses 400px and downloads the SVG
- **THEN** the file is 400 pixels wide and high, with the same margin in proportion as the preview

#### Scenario: Size saved
- **WHEN** the member saves at 400px and opens the designer again
- **THEN** the size shows 400px, and the saved image is 400 pixels wide and high

### Requirement: Saved QR logo shown again
Opening the QR designer of a route with a saved logo SHALL show the preview with that logo. A replaced logo SHALL be shown instead of the earlier one, whatever the browser has cached.

#### Scenario: Open again
- **GIVEN** a member added a logo and saved
- **WHEN** they leave the designer and open it again, at once or days later
- **THEN** the preview shows the code with the logo

#### Scenario: Logo replaced
- **GIVEN** a saved PNG logo
- **WHEN** a member saves another PNG as the logo and opens the designer again
- **THEN** the preview shows the new logo

### Requirement: QR logo file types
The QR designer SHALL accept a PNG, JPG, GIF, WebP or SVG image as the logo, and SHALL refuse any other file when it is chosen, with a message naming the accepted types.

#### Scenario: SVG logo
- **WHEN** a member saves an SVG logo and opens the designer again
- **THEN** the save is reported as successful and the preview shows the logo

#### Scenario: Other file
- **WHEN** a member chooses a text file or a BMP image
- **THEN** a message names the accepted types, and the preview does not change

### Requirement: Unusable QR logo does not blank the preview
When a logo cannot be loaded or read, the QR designer SHALL say so and SHALL draw the code without it. For a saved logo, Save SHALL be unavailable until the member chooses another image or removes the logo, so that the logo is not dropped unnoticed.

#### Scenario: Saved logo missing
- **WHEN** a member opens the designer of a route whose saved logo no longer exists
- **THEN** the preview shows the code without a logo, a message says the logo could not be loaded, and Save is unavailable

#### Scenario: Missing logo removed
- **WHEN** the member then removes the logo
- **THEN** the message goes away and Save is available

#### Scenario: Chosen file is not a readable image
- **WHEN** a member chooses a damaged image file
- **THEN** a message says it cannot be read, and the preview and the current logo stay as they were

### Requirement: Failed QR save is reported
The QR designer SHALL report a save as successful only when the logo, the image and the settings were all stored. When an upload is refused, it SHALL show an error and SHALL NOT change the saved settings.

#### Scenario: Logo upload refused
- **WHEN** a member saves a new logo and the storage refuses the upload
- **THEN** an error is shown, no success message appears, and the route's saved settings are unchanged

#### Scenario: Saving again
- **WHEN** the member then saves again and the upload is accepted
- **THEN** the logo is uploaded and the save is reported as successful
