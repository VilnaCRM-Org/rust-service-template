#!/bin/sh
# One-shot set-up of the local Kafka broker: the events topic with its retry and dead-letter topics
# (the service never creates topics) and the SCRAM user of the TLS listeners. It then idles and
# reports healthy, because `docker compose up --wait` is not reliable with an exited service.
#
# Environment: KAFKA_EVENTS_TOPIC, KAFKA_SASL_USERNAME, KAFKA_SASL_PASSWORD.
set -eu

broker=kafka:9092
bin=/opt/kafka/bin

for topic in "$KAFKA_EVENTS_TOPIC" "$KAFKA_EVENTS_TOPIC.retry" "$KAFKA_EVENTS_TOPIC.dlq"; do
  "$bin/kafka-topics.sh" --bootstrap-server "$broker" --create --if-not-exists --topic "$topic" \
    --partitions 3 --replication-factor 1
done
"$bin/kafka-configs.sh" --bootstrap-server "$broker" --alter --entity-type users --entity-name "$KAFKA_SASL_USERNAME" \
  --add-config "SCRAM-SHA-512=[password=$KAFKA_SASL_PASSWORD]" >/dev/null

touch /tmp/ready
exec sleep infinity
