pluginManagement {
    repositories {
        google {
            content {
                includeGroupByRegex("com\\.android.*")
                includeGroupByRegex("com\\.google.*")
                includeGroupByRegex("androidx.*")
            }
        }
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
        exclusiveContent {
            forRepository {
                ivy("https://raw.githubusercontent.com/google/fonts") {
                    patternLayout { artifact("[revision]/ofl/[organisation]/[module].[ext]") }
                    metadataSources { artifact() }
                }
            }
            filter {
                includeGroup("figtree")
                includeGroup("sofiasansextracondensed")
            }
        }
    }
}

rootProject.name = "mukke"
include(":app")
