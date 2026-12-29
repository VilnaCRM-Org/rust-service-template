workspace "Service architecture" "C4 model of the service: system context, containers and components." {
    !identifiers hierarchical
    model {
        properties {
            "structurizr.groupSeparator" "/"
        }
        apiClient = person "API client" "A person or program that calls the REST and GraphQL API."
        prometheus = softwareSystem "Prometheus" "Scrapes the metrics of the service from inside the cluster." {
            tags "External"
        }
        kafka = softwareSystem "Apache Kafka" "The events, retry and dead-letter topics." {
            tags "External"
        }
        flagRelay = softwareSystem "Flag service" "Answers feature flags over OFREP; optional." {
            tags "External"
        }
        system = softwareSystem "Service" "A VilnaCRM service built from the Rust service template." {
            database = container "Database" "Stores the data of every bounded context." "PostgreSQL 19" {
                tags "Database"
            }
            service = container "Service binary" "Serves REST under /api, GraphQL at /api/graphql, /api/health and /ping; also runs migrations, relays the outbox, consumes events and exports the API contracts." "Rust, axum, tokio" {
                compositionRoot = component "service" "Composition root: CLI, configuration, wiring, router, middleware, OpenAPI document, GraphQL schema." "Rust crate"
                group "Shared" {
                    group "Shared/Domain" {
                        sharedDomain = component "shared-domain" "Aggregate root, domain event, bus ports, technical ports, UUID and page value objects." "Rust crate" {
                            tags "Domain"
                        }
                    }
                    group "Shared/Application" {
                        sharedApplication = component "shared-application" "Problem document, problem-aware extractors, fallbacks, request timeout, GraphQL error helpers, outbox relay, message consumer, feature flags, metric sampling." "Rust crate" {
                            tags "Application"
                        }
                    }
                    group "Shared/Logging" {
                        sharedLogging = component "shared-logging" "Log format, scrubber, failure entry, panic hook and the wrapper of a credential." "Rust crate" {
                            tags "Infrastructure"
                        }
                    }
                    group "Shared/Infrastructure" {
                        sharedInfrastructure = component "shared-infrastructure" "In-process buses, cache adapter, clock, UUID generator, metric registry, connection pool, migrator, Kafka producer and consumer, outbox and processed-message stores, feature flags." "Rust crate" {
                            tags "Infrastructure"
                        }
                    }
                }
                group "Internal/HealthCheck" {
                    group "Internal/HealthCheck/Domain" {
                        healthCheckDomain = component "health-check-domain" "HealthProbe port, Dependency and HealthReport value objects." "Rust crate" {
                            tags "Domain"
                        }
                    }
                    group "Internal/HealthCheck/Application" {
                        healthCheckApplication = component "health-check-application" "HealthService and the GET /api/health handler." "Rust crate" {
                            tags "Application"
                        }
                    }
                    group "Internal/HealthCheck/Infrastructure" {
                        healthCheckInfrastructure = component "health-check-infrastructure" "PostgreSQL, cache and Kafka probes." "Rust crate" {
                            tags "Infrastructure"
                        }
                    }
                }
                group "CompanySubdomain/SomeModule" {
                    group "CompanySubdomain/SomeModule/Domain" {
                        someModuleDomain = component "some-module-domain" "ExampleApiResource aggregate, value objects, created event, repository port." "Rust crate" {
                            tags "Domain"
                        }
                    }
                    group "CompanySubdomain/SomeModule/Application" {
                        someModuleApplication = component "some-module-application" "Create command, get and list queries, audit subscriber, REST handlers, GraphQL resolvers." "Rust crate" {
                            tags "Application"
                        }
                    }
                    group "CompanySubdomain/SomeModule/Infrastructure" {
                        someModuleInfrastructure = component "some-module-infrastructure" "PostgreSQL repository adapter." "Rust crate" {
                            tags "Infrastructure"
                        }
                    }
                }
                compositionRoot -> sharedApplication "Uses fallbacks and middleware"
                compositionRoot -> sharedInfrastructure "Builds buses, cache and pool"
                compositionRoot -> healthCheckApplication "Mounts the health route"
                compositionRoot -> healthCheckInfrastructure "Registers the probes"
                compositionRoot -> someModuleApplication "Mounts routes, registers handlers and subscribers"
                compositionRoot -> someModuleInfrastructure "Registers the repository"
                compositionRoot -> sharedDomain "Wires the bus, clock and UUID ports"
                compositionRoot -> healthCheckDomain "Collects the probes behind the HealthProbe port"
                compositionRoot -> someModuleDomain "Holds the repository behind the repository port"
                compositionRoot -> sharedLogging "Installs the log format and the panic hook"
                sharedApplication -> sharedDomain "Uses bus errors"
                sharedApplication -> sharedLogging "Logs failures"
                sharedInfrastructure -> sharedDomain "Implements bus, cache, clock and UUID ports"
                sharedInfrastructure -> sharedLogging "Logs failures and wraps credentials"
                healthCheckDomain -> sharedDomain "Uses the shared error type"
                healthCheckApplication -> healthCheckDomain "Runs probes through the HealthProbe port"
                healthCheckApplication -> sharedApplication "Returns problem documents"
                healthCheckApplication -> sharedDomain "Formats the error chain of a failed probe"
                healthCheckApplication -> sharedLogging "Logs failed probes"
                healthCheckInfrastructure -> healthCheckDomain "Implements HealthProbe"
                healthCheckInfrastructure -> sharedDomain "Uses the Cache and broker health ports"
                someModuleDomain -> sharedDomain "Uses aggregate root, events and value objects"
                someModuleApplication -> someModuleDomain "Uses the aggregate and the repository port"
                someModuleApplication -> sharedDomain "Dispatches through the bus ports"
                someModuleApplication -> sharedApplication "Uses extractors and problem documents"
                someModuleApplication -> sharedLogging "Logs failed publications"
                someModuleInfrastructure -> someModuleDomain "Implements the repository port"
                someModuleInfrastructure -> sharedDomain "Uses shared value objects"
                someModuleInfrastructure -> sharedInfrastructure "Appends outbox rows"
                sharedInfrastructure -> database "Opens the connection pool and applies migrations" "SQL over TCP"
                healthCheckInfrastructure -> database "Runs SELECT 1" "SQL over TCP"
                someModuleInfrastructure -> database "Reads and writes example_api_resources" "SQL over TCP"
            }
        }
        apiClient -> system.service "Calls the REST and GraphQL API" "HTTP, JSON"
        system.service.sharedInfrastructure -> kafka "Publishes and consumes events" "Kafka protocol, TLS"
        system.service.sharedInfrastructure -> flagRelay "Evaluates feature flags" "HTTP, OFREP"
        prometheus -> system.service "Scrapes /metrics on the management port" "HTTP, Prometheus text"
    }
    views {
        systemContext system "SystemContext" "The service, its callers and the systems it depends on." {
            include *
            autolayout lr
        }
        container system "Containers" "The service binary and its database." {
            include *
            autolayout lr
        }
        component system.service "Components" "One component per workspace crate, grouped by bounded context and layer." {
            include *
            autolayout tb
        }
        styles {
            element "Person" {
                shape Person
            }
            element "Database" {
                shape Cylinder
            }
            element "External" {
                background #999999
                color #ffffff
            }
            element "Domain" {
                background #2e7d32
                color #ffffff
            }
            element "Application" {
                background #1565c0
                color #ffffff
            }
            element "Infrastructure" {
                background #6a1b9a
                color #ffffff
            }
        }
    }
}
