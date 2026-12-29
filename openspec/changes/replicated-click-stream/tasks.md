# Tasks

## 1. Trial

- [x] 1.1 Write the trial with three servers, kills, a backlog and a check for lost and repeated clicks
- [x] 1.2 Run a short version on a development computer and record the results

## 2. Shared stream code

- [x] 2.1 Make the Kinesis producer independent of the stream service
- [x] 2.2 Add NATS settings: servers, sign-in, stream names, copies, size and age; services create missing streams
- [x] 2.3 Add publishing to NATS
- [x] 2.4 Add the lease and position in one value, with tests for taking over, losing it and lost answers
- [x] 2.5 Add the reader with its lag, deleted clicks, and streams that were created again
- [x] 2.6 Test all of it against a real NATS server

## 3. Services

- [x] 3.1 Click Router: clicks and conversions over NATS, and a queue of 100,000 clicks
- [x] 3.2 Click Tracker: reading and publishing over NATS
- [x] 3.3 Click Aggregator and Conversion Attributor: reading over NATS

## 4. Local stack and documentation

- [x] 4.1 NATS in the local stack, and the local services on it
- [x] 4.2 Update the pages on architecture and development

## 5. Test with the real services

- [x] 5.1 Clicks and a conversion from Click Router to ClickHouse, with the services started in any order
- [x] 5.2 Three NATS servers under load: the leading server is killed, then each service, then all servers with a backlog; every click is stored
- [x] 5.3 A second reader takes over within a minute, and overlapping readers store nothing twice

## 6. Decision on the AX42

- [ ] 6.1 Run the full trial on the first AX42, once more with the databases under load, and record the results
- [ ] 6.2 Decide: NATS, or the same trial with RabbitMQ Streams

## 7. Remove Fluvio, after 6.2 (7.3 was done before it)

- [ ] 7.1 Remove its code, settings, setup jobs, the `fluvio-cli` image, and make NATS the default
- [ ] 7.2 An alert on the lag and size of streams, or leave it to `hetzner-cluster`
- [x] 7.3 `infra/hetzner-budget` on NATS, with its documentation

## 8. Before the first paying customer

- [ ] 8.1 Run the trial on three AX42, switching off a whole server
