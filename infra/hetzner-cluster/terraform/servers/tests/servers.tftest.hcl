mock_provider "hcloud" {
  mock_resource "hcloud_ssh_key" {
    defaults = { id = "1" }
  }
  mock_resource "hcloud_server" {
    defaults = { ipv4_address = "192.0.2.1" }
  }
}

variables {
  name        = "test"
  location    = "hel1"
  server_type = "cpx42"
  public_key  = "ssh-ed25519 AAAA"
  names       = ["one"]
}

run "one_server" {
  assert {
    condition     = output.servers == { one = "192.0.2.1" } && hcloud_server.this["one"].name == "test-one"
    error_message = "The output must have the form that the platform needs."
  }
}

run "two_servers" {
  command = plan
  variables {
    names = ["one", "two"]
  }
  expect_failures = [var.names]
}

run "arm" {
  command = plan
  variables {
    server_type = "cax31"
  }
  expect_failures = [var.server_type]
}
