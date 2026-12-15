# traffic-sources Specification

## Purpose

Records where each click came from (the referring site, an in-app browser, or nowhere) and reports clicks by source, so marketers can see which channels drive their traffic.

## Requirements

### Requirement: Clicks record the referring host
Each click SHALL record the host of the referring page, taken from the request's Referer header, lower-cased and without a leading `www.`. Only the host SHALL be recorded: the referrer's path, query string and fragment SHALL NOT be stored. Recording the source SHALL NOT delay the redirect.

#### Scenario: Referred click
- **WHEN** a visitor follows a short link from `https://www.News.example.com/story?id=7`
- **THEN** the click's referring host is `news.example.com`, and no other part of that URL is stored

#### Scenario: No referrer
- **WHEN** a click arrives without a Referer header, or with one that is not a valid URL
- **THEN** the click's source is direct

### Requirement: In-app browsers are a source
When a click's browser is a known in-app browser of a social or messaging app, its source SHALL be that app, whether or not a referrer was sent. Otherwise its source SHALL be its referring host, or direct when it has none.

#### Scenario: Instagram in-app browser
- **WHEN** a click comes from Instagram's in-app browser without a Referer header
- **THEN** the click's source is Instagram, not direct

#### Scenario: Ordinary browser
- **WHEN** a click comes from desktop Chrome with referrer host `news.example.com`
- **THEN** the click's source is `news.example.com`

### Requirement: Clicks by source
Source statistics SHALL report, for each source, its clicks, unique clicks and distinct visitors. They SHALL follow the same workspace, route and period filters and accuracy rules as the other click statistics.

#### Scenario: Two sources
- **WHEN** a route receives 70 clicks from `news.example.com` and 30 direct clicks in a week
- **THEN** its source breakdown for that week shows `news.example.com` with 70 clicks and direct with 30

### Requirement: Sources on the Dashboard and route analytics
The Dashboard and route analytics SHALL show a Traffic Sources chart for the selected period. By default it SHALL list the five largest sources by clicks and Direct as its own entry, followed by Other with the clicks of every remaining source. A "Show all" control SHALL expand it to the ten largest sources, Direct and Other, and collapse it again. Clicks made before sources were recorded SHALL be stated in one line below the list, not as a bar.

#### Scenario: Many sources
- **WHEN** a workspace's clicks in the period come from 25 sources
- **THEN** the chart lists the five largest, Direct, then Other with the remaining clicks, and "Show all" lists the ten largest, Direct, then Other

#### Scenario: Few sources
- **WHEN** clicks in the period come from three sources
- **THEN** all three are listed, with no Other entry and no "Show all" control

#### Scenario: Clicks from before recording
- **WHEN** 40 clicks in the period were made before sources were recorded
- **THEN** a line below the list says 40 clicks have no recorded source

### Requirement: Source data begins at its launch
Clicks recorded before sources were captured SHALL NOT be reported as direct. When the selected period starts before the date sources began, the source breakdown SHALL report those clicks as not recorded, and the chart SHALL say from which date sources are available.

#### Scenario: Period spans the launch
- **WHEN** a member views a 90-day period and sources began being recorded 30 days ago
- **THEN** clicks from the first 60 days appear as not recorded, not as direct, and the chart names the start date
