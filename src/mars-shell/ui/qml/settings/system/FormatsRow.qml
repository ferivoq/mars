pragma ComponentBehavior: Bound
import QtQuick

SearchedRow {
    id: formatsRow

    required property var region
    readonly property string sameName: "Same as language"
    readonly property bool same: region.formats?.same_as_language === true

    key: "formats"
    title: "Formats"
    sub: region.formats ? Format.sampleOf(region.formats.id, region.formats.paper ?? "") : ""
    value: !region.formats ? "" : same ? sameName : region.formats.country
    verb: "region.countries"
    placeholder: "Search countries"
    chosen: same ? sameName : region.formats?.country_code ?? ""
    rowsIn: (reply, query) => {
        const typed = query.trim().toLowerCase()
        const own = { id: sameName, title: sameName, locale: "", paper: region.language?.paper ?? "" }
        const countries = reply.countries.map(country => ({ id: country.country_code, title: country.name, locale: country.id, paper: country.paper }))
        return sameName.toLowerCase().includes(typed) ? [own].concat(countries) : countries
    }
    subOf: country => Format.sampleOf(country.locale || (region.language?.id ?? ""), country.paper)
    changeFor: country => ({ formats: country.locale })
}
