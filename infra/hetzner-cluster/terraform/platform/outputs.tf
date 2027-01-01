output "addresses" {
  description = "shortLinks in services.yaml needs those of links. The firewall of the servers needs all."
  value       = { for key, balancer in hcloud_load_balancer.this : key => { ipv4 = balancer.ipv4, ipv6 = balancer.ipv6 } }
}

output "buckets" {
  value = { for key, bucket in minio_s3_bucket.this : key => bucket.bucket }
}

output "dns_records" {
  description = "Hetzner has them if dns_zone is set. Otherwise enter them at your DNS provider."
  value       = [for record in values(local.records) : "${record.host} ${record.type} ${record.value}"]
}

output "nameservers" {
  description = "Set them at the registrar, after all other records of the domain are in the zone."
  value       = var.dns_zone == "" ? [] : hcloud_zone.this[0].authoritative_nameservers.assigned
}
