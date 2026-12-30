set -eu
rm -rf /prometheus/*
promtool tsdb create-blocks-from openmetrics --quiet /history/demo.om /prometheus
exec prometheus --config.file=/etc/prometheus/prometheus.yml --storage.tsdb.path=/prometheus --web.listen-address=127.0.0.1:9091
