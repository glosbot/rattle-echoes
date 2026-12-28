// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::{class, numbers};
use crate::table::table;
use crate::table::{Class, call, call_class, get, get_set, number};
use crate::units::UNITS_MANAGER;
use crate::{
    App, BASE, Base, Design, Document, Documents, Error, Give, ImportManager, Item, MaterialLibraries, NamedViews,
    Object, Result, Take, UnitsManager, Value, Viewport,
};

/// The names of the module `adsk` itself.
pub static ADSK: Class = table!(
    core,
    "adsk",
    None,
    &[
        // Lets the window of Fusion catch up. There is no window here, so there is nothing to wait for.
        call_class("doEvents", &[], |_, _, _| Ok(Value::Bool(true))),
    ],
);

class!(Application: Base, APPLICATION);

pub static APPLICATION: Class = table!(
    core,
    "Application",
    Some(&BASE),
    &[
        get("activeDocument", |o| Application::of(o).active_document().give()),
        get("activeProduct", |o| Application::of(o).active_product().give()),
        get("activeViewport", |o| Application::of(o).active_viewport().give()),
        get("documents", |o| Application::of(o).documents().give()),
        call("fireCustomEvent", &["eventId", "additionalInfo?"], |o, a| Application::of(o)
            .fire_custom_event(&a.at::<String>(0)?, &a.or(1, String::new())?)
            .give()),
        call_class("get", &[], |_, app, _| Application::get(app).give()),
        get("importManager", |o| Application::of(o).import_manager().give()),
        call_class("log", &["message", "level?", "type?"], |_, app, a| {
            let (level, log) = (a.or(1, LogLevels::InfoLogLevel)?, a.or(2, LogTypes::ConsoleLogType)?);
            Application::log(app, &a.at::<String>(0)?, level, log).give()
        }),
        get("materialLibraries", |o| Application::of(o).material_libraries().give()),
        get("measureManager", |o| Application::of(o).measure_manager().give()),
        get("userInterface", |o| Application::of(o).user_interface().give())
    ],
);

impl Application {
    /// The one running Fusion.
    pub fn get(app: &App) -> Result<Application> {
        Ok(Application::of(&Base::new::<Application>(app, Item::Design)))
    }

    /// The documents that are open. Here that is one.
    pub fn documents(&self) -> Result<Documents> {
        self.same()
    }

    /// What is reached through Fusion belongs to the document in front.
    pub(crate) fn front<T: Object>(&self) -> Result<T> {
        Ok(T::wrap(Base::new::<T>(&self.app()?.active(), Item::Design)))
    }

    /// The libraries of looks and materials.
    pub fn material_libraries(&self) -> Result<MaterialLibraries> {
        self.front()
    }

    /// The windows and messages. What a design says there is kept for the report.
    pub fn user_interface(&self) -> Result<UserInterface> {
        self.same()
    }

    /// The view of the open document.
    pub fn active_viewport(&self) -> Result<Viewport> {
        self.front()
    }

    /// The design of the open document.
    pub fn active_product(&self) -> Result<Product> {
        Ok(Product::of(self.front::<Design>()?.base()))
    }

    /// The open document.
    pub fn active_document(&self) -> Result<Document> {
        self.front()
    }

    /// What reads files into the design.
    pub fn import_manager(&self) -> Result<ImportManager> {
        self.front()
    }

    /// A line for the report of the build.
    pub fn log(app: &App, message: &str, _level: LogLevels, _type_: LogTypes) -> Result<bool> {
        app.say(String::from(message))?;
        Ok(true)
    }
}

numbers!(
    LogTypes, LOG_TYPES, core {
        FileLogType = 0,
        ConsoleLogType = 1,
    }
);

numbers!(
    LogLevels, LOG_LEVELS, core {
        ErrorLogLevel = 0,
        WarningLogLevel = 1,
        InfoLogLevel = 2,
    }
);

class!(Product: Base, PRODUCT);

pub static PRODUCT: Class = table!(
    core,
    "Product",
    Some(&BASE),
    &[
        get("namedViews", |o| Product::of(o).named_views().give()),
        get("parentDocument", |o| Product::of(o).parent_document().give()),
        get("unitsManager", |o| Product::of(o).units_manager().give()),
    ],
);

impl Product {
    /// The views with a name that the design keeps.
    pub fn named_views(&self) -> Result<NamedViews> {
        self.same()
    }

    /// The document that it belongs to.
    pub fn parent_document(&self) -> Result<Document> {
        self.same()
    }

    /// The units of the document.
    pub fn units_manager(&self) -> Result<UnitsManager> {
        Ok(UnitsManager::of(self.same::<FusionUnitsManager>()?.base()))
    }
}

class!(FusionUnitsManager: UnitsManager, FUSION_UNITS_MANAGER);

pub static FUSION_UNITS_MANAGER: Class = table!(
    fusion,
    "FusionUnitsManager",
    Some(&UNITS_MANAGER),
    &[get_set(
        "distanceDisplayUnits",
        |o| FusionUnitsManager::of(o).distance_display_units().give(),
        |o, a| FusionUnitsManager::of(o).set_distance_display_units(a.at(0)?)
    )]
);

class!(UserInterface: Base, USER_INTERFACE);

pub static USER_INTERFACE: Class = table!(
    core,
    "UserInterface",
    Some(&BASE),
    &[call("messageBox", &["text", "title?", "buttons?", "icon?"], |o, a| {
        UserInterface::of(o)
            .message_box(
                &a.at::<String>(0)?,
                &a.or(1, String::new())?,
                a.or(2, MessageBoxButtonTypes::OKButtonType)?,
                a.or(3, MessageBoxIconTypes::NoIconIconType)?,
            )
            .give()
    })],
);

impl UserInterface {
    /// Fusion waits for a click here. Nobody clicks in a build, so the text goes into the report.
    pub fn message_box(
        &self,
        text: &str,
        title: &str,
        _buttons: MessageBoxButtonTypes,
        _icon: MessageBoxIconTypes,
    ) -> Result<DialogResults> {
        let text = if title.is_empty() { String::from(text) } else { format!("{title}: {text}") };
        self.app()?.say(text)?;
        Ok(DialogResults::DialogOK)
    }
}

numbers!(
    MessageBoxIconTypes, MESSAGE_BOX_ICON_TYPES, core {
        NoIconIconType = 0,
        QuestionIconType = 1,
        InformationIconType = 2,
        WarningIconType = 3,
        CriticalIconType = 4,
    }
);

numbers!(
    MessageBoxButtonTypes, MESSAGE_BOX_BUTTON_TYPES, core {
        OKButtonType = 0,
        OKCancelButtonType = 1,
        RetryCancelButtonType = 2,
        YesNoButtonType = 3,
        YesNoCancelButtonType = 4,
    }
);

numbers!(
    DialogResults, DIALOG_RESULTS, core {
        DialogError = -1,
        DialogOK = 0,
        DialogCancel = 1,
        DialogYes = 2,
        DialogNo = 3,
    }
);
