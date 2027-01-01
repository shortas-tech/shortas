mock_provider "hcloud" {
  mock_resource "hcloud_load_balancer" {
    defaults = { id = "1", ipv4 = "192.0.2.10", ipv6 = "2001:db8::10" }
  }
}
mock_provider "minio" {}

variables {
  name             = "test"
  location         = "fsn1"
  domain           = "example.com"
  short_link_names = ["go.example.com", "links.example.com"]
  servers          = { one = "192.0.2.1" }
  protected        = false
}

run "one_server" {
  assert {
    condition     = length(hcloud_load_balancer_target.this) == 2 && length(hcloud_load_balancer_service.this) == 4
    error_message = "Both load balancers must reach the server, with HTTP and HTTPS."
  }
  assert {
    condition = alltrue([for service in hcloud_load_balancer_service.this :
    service.proxyprotocol && service.protocol == "tcp" && service.health_check[0].port == 10256 && service.health_check[0].protocol == "tcp"])
    error_message = "Every service must pass on the visitor's address and check the server."
  }
  assert {
    condition     = hcloud_load_balancer_service.this["links-443"].destination_port == 30443 && hcloud_load_balancer_service.this["names-443"].destination_port == 31443
    error_message = "Short links go to Click Router, our names to Traefik."
  }
  assert {
    condition     = jsondecode(minio_s3_bucket_policy.images.policy).Statement[0].Action == ["s3:GetObject"] && minio_s3_bucket_cors.images.cors_rule[0].allowed_origins == tolist(["https://app.example.com"])
    error_message = "Anyone may read an image, and only the dashboard upload one."
  }
  assert {
    condition     = length(hcloud_zone.this) == 0 && length(output.dns_records) == 20
    error_message = "Without a zone, nothing may be created in DNS, and the records be shown."
  }
}

run "three_servers_and_dns" {
  variables {
    servers  = { one = "192.0.2.1", two = "192.0.2.2", three = "192.0.2.3" }
    dns_zone = "example.com"
  }
  assert {
    condition     = length(hcloud_load_balancer_target.this) == 6
    error_message = "Both load balancers must reach all servers."
  }
  assert {
    condition     = hcloud_zone_rrset.this["example.com A"].name == "@" && hcloud_zone_rrset.this["go.example.com AAAA"].name == "go" && hcloud_zone_rrset.this["app.example.com A"].name == "app"
    error_message = "Names of records must be relative to the zone."
  }
}

run "two_servers" {
  command = plan
  variables {
    servers = { one = "192.0.2.1", two = "192.0.2.2" }
  }
  expect_failures = [var.servers]
}

run "other_zone" {
  command = plan
  variables {
    dns_zone = "example.org"
  }
  expect_failures = [var.dns_zone]
}
