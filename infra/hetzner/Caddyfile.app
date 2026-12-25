{$DASHBOARD_HOSTNAME} {
	reverse_proxy dashboard:80
}

{$LANDING_HOSTNAME} {
	reverse_proxy landing:80
}

{$DOCS_HOSTNAME} {
	reverse_proxy docs:80
}

{$API_HOSTNAME} {
	reverse_proxy api:8080
}

{$ADMIN_HOSTNAME} {
	header X-Robots-Tag "noindex, nofollow"
	reverse_proxy admin:80
}
