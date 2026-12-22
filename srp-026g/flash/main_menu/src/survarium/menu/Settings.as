package survarium.menu
{
   import flash.display.DisplayObject;
   import flash.display.Graphics;
   import flash.display.MovieClip;
   import flash.events.Event;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import flash.text.TextFormatAlign;
   import flash.utils.Dictionary;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ButtonBar;
   import scaleform.clik.controls.DropdownMenu;
   import scaleform.clik.controls.ListItemRenderer;
   import scaleform.clik.controls.OptionStepper;
   import scaleform.clik.controls.TileList;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.IndexEvent;
   import scaleform.clik.events.ListEvent;
   import survarium.buttons.CheckBoxMultiline;
   import survarium.constants.KeyBindGroup;
   import survarium.controls.Message;
   
   public class Settings extends UIComponent
   {
      
      // The tab of the key bindings (opening it applies the keys).
      private static const KEYS_TAB:int = 1;
      
      protected static var _labels_dict:Dictionary;
      
      protected var _ignoreChange:Boolean = false;
      
      protected var _lastIndex:uint = 0;
      
      protected var _changes:int = 0;
      
      protected var _changed:Dictionary = new Dictionary();
      
      protected var _elements:Dictionary = new Dictionary();
      
      protected var _setters:Dictionary = new Dictionary();
      
      protected var _keys:Array;
      
      protected var _content:Array = new Array();
      
      protected var _labels:Array;
      
      protected var _content_values:Array = [[],[],[],[]];
      
      protected var _labels_map:Array = new Array();
      
      protected var _element_map:Array = new Array();
      
      protected var _tabs_map:Array = ["gameplay_options_type","controllers_options_type","video_options_type","sound_options_type"];
      
      public var tabs:ButtonBar;
      
      public var textFieldLabel:TextField;
      
      public var settings_content:MovieClip;
      
      public var btn_cancel:Button;
      
      public var btn_accept:Button;
      
      public var btn_close:Button;
      
      public var bottomContainer:MovieClip;
      
      protected var _exitLabel:String = "_exitLabel";
      
      protected var _cancelLabel:String = "_cancelLabel";
      
      // The gameplay tab's Language choice (exe patch 79): a pick is a change
      // of the tab as its options are, saved by Apply.
      protected var _language:SrpLanguage;
      
      // The gameplay tab's "HUD:" group: the checkboxes the exe keeps in user.cfg
      // (patch 83: "Hide player scores", "Names on map", "Names on minimap"), with the stock
      // quest progress and minimap controls under them (layoutGameplay). A
      // toggle is a change of the tab as the Language pick is, saved by Apply.
      protected var _hudGroup:SrpCheckGroup;
      
      private static const HUD_OPTIONS:Array = ["srp_hide_scores","srp_map_names","srp_minimap_names"];

      // The gameplay tab's "Start oxygen tank on respawn" (exe patch 252, docs/notes/tank-autostart.md), the left
      // column's last row, under Language (layoutGameplay): kept in user.cfg as the HUD group's checkboxes are
      // (patch 83), a toggle a change of the tab saved by Apply.
      protected var _tankAutostart:SrpCheckOption;

      // The Graphics tab's "Performance readout" (exe patch 285, docs/notes/perf-readout.md), a row of the right
      // column under its last quality row (placePerfReadout): kept in user.cfg as the HUD group's checkboxes are
      // (patch 83), a toggle a change of the tab saved by Apply; the exe shows it at once.
      protected var _perfReadout:SrpCheckOption;

      // The HUD group's options that go with the map's controls, in order over Static minimap (layoutGameplay).
      private static const MAP_OPTIONS:Array = ["srp_map_names","srp_minimap_names"];
      
      // The gameplay tab's spacing, read from its own groups (the timeline's) the first
      // time it is laid out (layoutGameplay); null until then.
      protected var _gameplaySpacing:Object = null;
      
      // The HUD group's crosshair list (Dynamic, Static: the stock static crosshair; Hidden: patch 83).
      protected var _crosshair:SrpCrosshairChoice;
      
      // The HUD group's hit marker list (patch 83: All hit markers, Kill marker only, Hidden hit markers).
      protected var _hitMarkers:SrpHitMarkerChoice;
      
      // The Graphics tab's Renderer list (patch 83's `srp_dxvk`, which the game reads at its next
      // start: docs/notes/dxvk-option.md) and its Vulkan options' button, under Monitor (SrpVideoTab). A
      // pick or an option changed is a change of the tab.
      protected var _renderer:SrpRendererChoice;
      
      // "Applies after restart." (the exe's text, root.srp_hud_texts) beside Apply, on every tab, while a saved
      // setting is not the one this process runs: the Language choice's or the Renderer's (its options, render
      // scale, frame rate limit, Borderless). In the window's bottom panel left of Apply, right aligned, centred
      // on the buttons' row; a long text takes two lines.
      protected var _restartNote:TextField;
      
      // The restart note off the bottom panel's left edge and off Apply.
      private static const RESTART_GAP:Number = 8;
      
      // The HUD group's own texts (setHudTexts); null until the exe answers.
      protected var _hudTexts:Array = null;
      
      // The controls tab's "Lock vertical sensitivity" and its slider (exe patch 112), under
      // the stock Mouse sensitivity slider (layoutControls). A change of either is a change of the
      // tab, saved by Apply.
      protected var _mouse:SrpMouseVertical;

      // The controls tab's "Aim sensitivity" and "Scope sensitivity" (exe patch 112,
      // docs/notes/mouse-options.md): multipliers of the normal sensitivity aimed (low zoom: iron sights, red
      // dots) and aimed through a scope (high zoom), under the vertical slider in this order (layoutControls).
      // A move or a typed value is a change of the tab, saved by Apply.
      protected var _aims:Array;

      // The controls tab's mouse acceleration (exe patch 112): its two sliders and the tip, a group of the
      // right column under the key hold time (layoutControls). A move or a typed value of either is a change
      // of the tab, saved by Apply.
      protected var _accel:SrpAccel;

      // The gameplay tab's "Field of view" slider (patch 22's uro_fov, kept by exe patch 83), a group
      // of the right column under the HUD group (layoutGameplay). A move is a change of the tab, saved by Apply.
      protected var _fov:SrpFieldOfView;

      // The gameplay tab's "Weapon view" (exe patch 219): a button under the field of view opening a
      // window in the Settings window's skin, as Key bindings' (layoutGameplay). A move or a toggle is a change
      // of the tab, saved by Apply.
      protected var _weaponView:SrpWeaponView;
      
      // The sound tab's "Test microphone" button (exe patch 66), under the Microphone list. Not a
      // setting: a press is no change of the tab.
      protected var _micTest:SrpMicTest;
      
      // The sound tab's "Microphone" list (exe patch 66), between "Use microphone" and the test
      // button, in the hidden sensitivity slider's place: a pick is used at once (the test and push-to-talk) and is a change of the tab as the
      // Language pick is, saved by Apply; its revert (Cancel, leaving without Apply) uses the saved one.
      protected var _microphone:SrpMicrophone;
      
      // The controls tab's places, read from its timeline the first time it is laid out
      // (layoutControls); null until then.
      protected var _controlsSpacing:Object = null;
      
      // The controls tab's "Bindings" button and its window: the keyboard, the mouse and every key row (SrpKeysWindow).
      protected var _keysWindow:SrpKeysWindow;

      // The controls tab's "Key hold time" slider (exe patch 258's srp_hold_time), in the left column
      // over the Bindings button (layoutControls). A move is a change of the tab, saved by Apply.
      protected var _holdTime:SrpHoldTime;
      
      public function Settings()
      {
         super();
      }
      
      public static function get_label(key:String) : String
      {
         if(!_labels_dict[key])
         {
            return "#" + key;
         }
         return _labels_dict[key];
      }
      
      override public function set x(value:Number) : void
      {
         super.x = int(value);
      }
      
      override public function set y(value:Number) : void
      {
         super.y = int(value);
      }
      
      public function setDataProvider(tabIndex:uint, elementId:uint, items:Array) : void
      {
         if(!items)
         {
            return;
         }
         var control:* = this.settings_content[this._element_map[tabIndex][elementId]];
         if(!control)
         {
            return;
         }
         control.dataProvider = new DataProvider(items);
      }
      
      public function setValue(tabIndex:uint, elementId:uint, value:Number, isBaseline:Boolean = true) : void
      {
         var control:*;
         trace("setValue");
         this._content_values[tabIndex][elementId] = value;
         if(isBaseline)
         {
            _ignoreChange = true;
            control = this.settings_content[this._element_map[tabIndex][elementId]];
            this._elements[control] = value;
         }
         this.update_value(tabIndex,elementId,isBaseline);
         addEventListener(Event.RENDER,this.endRender);
      }
      
      public function setValues(tabIndex:uint, values:Array, isBaseline:Boolean = true) : void
      {
         if(!values)
         {
            return;
         }
         var i:uint = 0;
         var control:*;
         while(i < values.length)
         {
            this._content_values[tabIndex][values[i].id] = values[i].value;
            if(isBaseline)
            {
               control = this.settings_content[this._element_map[tabIndex][values[i].id]];
               this._elements[control] = values[i].value;
            }
            i++;
         }
         if(this.tabs.selectedIndex == tabIndex)
         {
            this.update_values(tabIndex,isBaseline);
         }
      }
      
      public function setKeybindings(keys:Array) : void
      {
         _keys = keys;
         var i:uint = 0;
         while(i < this._keys.length)
         {
            this._keys[i].defKey = this._keys[i].key;
            i++;
         }
      }
      
      public function setKeybind(actionId:uint, key:String, isDefault:Boolean) : void
      {
         var i:uint;
         if(this._keys)
         {
            i = 0;
            while(i < this._keys.length)
            {
               if(this._keys[i].action_id == actionId)
               {
                  if(isDefault)
                  {
                     this._keys[i].defKey = key;
                  }
                  else
                  {
                     this._keys[i].enter = true;
                  }
                  this._keys[i].key = key;
               }
               i++;
            }
         }
         if(!isDefault)
         {
            this.btn_cancel.label = this._cancelLabel;
            this.btn_accept.enabled = true;
            _changes += 1;
         }
         if(this.settings_content.keysLobby)
         {
            this.settings_content.keysLobby.invalidateData();
         }
         if(this.settings_content.keysLobby)
         {
            this.settings_content.keysChat.invalidateData();
         }
         if(this.settings_content.keysLobby)
         {
            this.settings_content.keysGame.invalidateData();
         }
         this._keysWindow.refresh();
      }
      
      // The exe's table of the keys for the Bindings window (root.srp_keys, key_bindings.rs).
      public function setBindingKeys(table:String) : void
      {
         this._keysWindow.answerKeys(table);
         // the window's holds that wait for Apply: a change of the tab, as a row's key set
         this.listChanged(this._keysWindow,this._keysWindow.holdsPending);
      }
      
      // The exe's answer to the Language choice (root.srp_language): the saved
      // language is selected, so no pick is pending.
      public function setLanguage(values:Array) : void
      {
         this._language.answer(values);
         this.languageChanged(null);
         this.showRestart();
         this.layoutGameplay();
      }
      
      // The exe's answer to a setting of the HUD group (root.srp_check_option):
      // its name, label and saved state (shown, so no change is pending).
      public function setCheckOption(values:Array) : void
      {
         if(values.length > 0 && values[0] == SrpWeaponView.WORLD)
         {
            this._weaponView.answerCheck(values.slice(1));
            this.weaponViewChanged(null);
            return;
         }
         if(values.length > 0 && values[0] == SrpMouseVertical.LOCKED)
         {
            this._mouse.answerLock(values.slice(1));
            this.mouseChanged(null);
            this.layoutControls();
            return;
         }
         if(values.length > 0 && values[0] == SrpCrosshairChoice.NAME)
         {
            this._crosshair.answer(values.slice(1));
            this.crosshairChanged(null);
            return;
         }
         if(values.length > 0 && values[0] == SrpHitMarkerChoice.NAME)
         {
            this._hitMarkers.answer(values.slice(1));
            this.hitMarkersChanged(null);
            return;
         }
         if(values.length > 0 && SrpRendererChoice.named(values[0]))
         {
            this._renderer.answer(values);
            this.rendererChanged(null);
            this.showRestart();
            return;
         }
         this._hudGroup.answer(values);
         if(values.length > 0 && values[0] == this._tankAutostart.name)
         {
            this._tankAutostart.answer(values.slice(1,3));
         }
         if(values.length > 0 && values[0] == this._perfReadout.name)
         {
            this._perfReadout.answer(values.slice(1,3));
         }
         var option:SrpCheckOption = values.length > 0 ? this.checkNamed(values[0]) : null;
         if(option != null)
         {
            this.checkChanged(option);
         }
      }
      
      // The exe's answer to the vertical sensitivity (root.srp_slider_option, patch 112): its name,
      // label and saved hundredths.
      public function setSliderOption(values:Array) : void
      {
         if(values.length > 0 && values[0] == SrpFieldOfView.NAME)
         {
            this._fov.answer(values);
            this.fovChanged(null);
            this.layoutGameplay();
            return;
         }
         if(values.length > 0 && SrpWeaponView.owns(values[0]))
         {
            this._weaponView.answerSlider(values);
            this.weaponViewChanged(null);
            this.layoutGameplay();
            return;
         }
         if(values.length > 0 && values[0] == SrpHoldTime.NAME)
         {
            this._holdTime.answer(values);
            this.holdTimeChanged(null);
            this.layoutControls();
            return;
         }
         var aim:SrpMouseSlider = values.length > 0 ? this.aimNamed(values[0]) : null;
         if(aim != null)
         {
            aim.answer(values);
            this.aimChanged(null);
            this.layoutControls();
            return;
         }
         if(values.length > 0 && this._accel.owns(values[0]))
         {
            this._accel.answer(values);
            this.accelChanged(null);
            this.layoutControls();
            return;
         }
         this._mouse.answerVertical(values);
         this.mouseChanged(null);
         this.layoutControls();
      }
      
      // The exe's word of the microphone test (root.srp_mic_test): its button's text now.
      public function setMicTest(text:String) : void
      {
         this._micTest.answer(text);
      }
      
      // The exe's answer to the Microphone list (root.srp_microphone): the shown device selected, so
      // no pick is pending (unless one not applied yet is still listed).
      public function setMicrophone(values:Array) : void
      {
         this._microphone.answer(values);
         this.microphoneChanged(null);
         this.layoutVoice();
      }
      
      // The weapon view's texts (root.srp_weapon_view_texts, patch 219): its heading.
      public function setWeaponViewTexts(values:Array) : void
      {
         this._weaponView.answerTexts(values);
         this.layoutGameplay();
      }
      
      // The HUD group's own texts (root.srp_hud_texts): the heading, "Hide quests", the crosshair
      // list's three choices, "Static minimap"; then the Renderer list's two choices, the restart note's
      // text, and the Vulkan options' button and its five options' hints; then the Key bindings button's text
      // and its window's five kinds of action (SrpKeysWindow), then the two Graphics checkbox hints, then
      // the other Graphics rows' hints (SrpVideoTab.HINTED's order).
      public function setHudTexts(values:Array) : void
      {
         if(values.length >= 15)
         {
            _hudTexts = values;
            this.applyHudTexts();
            this._renderer.texts(values[6],values[7],values[9],values.slice(10,15));
            this.restartText(values[8]);
         }
         if(values.length >= 21)
         {
            this._keysWindow.texts(values[15],values.slice(16,21));
         }
         if(values.length >= 23 && this.settings_content.currentFrame == SrpVideoTab.VIDEO_FRAME)
         {
            this._renderer.effects.texts(values.slice(40));
            SrpRendererChoice.hint(this._renderer.borderless.box,values[21]);
            SrpRendererChoice.hint(this.settings_content._vsync,values[22]);
            SrpVideoTab.hints(this.settings_content,this._renderer,this._perfReadout.box,values.slice(23));
            this._renderer.needs.texts(values);
         }
      }
      
      // The HUD group's texts on its controls: the stock ones' labels (which each bind of the tab
      // sets again from the exe's settings) replaced.
      protected function applyHudTexts() : void
      {
         var c:MovieClip = this.settings_content;
         if(this._hudTexts == null || c.currentFrame != 1)
         {
            return;
         }
         this._hudGroup.title(this._hudTexts[0]);
         c._setter_static_show_quests.label = this._hudTexts[1];
         this._crosshair.texts(this._hudTexts[2],this._hudTexts[3],this._hudTexts[4]);
         c._setter_static_minimap.label = this._hudTexts[5];
      }
      
      // The restart note's text: its lines centred on the buttons' row.
      protected function restartText(text:String) : void
      {
         var note:TextField = this._restartNote;
         note.text = text;
         note.height = note.textHeight + 4;
         note.y = this.btn_accept.y + (this.btn_accept.height - note.height) / 2;
         this.showRestart();
      }
      
      // The restart note shown while a saved setting is not the running one (an answer of the exe, Apply).
      protected function showRestart() : void
      {
         this._restartNote.visible = this._language.restart || this._renderer.restart;
      }
      
      // The stock checkboxes the HUD group shows inverted: "Hide quests" is the stock "Show quest
      // progress in match" unchecked. The menu shows and takes the opposite of the stock value; the
      // exe gives and gets the stock one (update_value, someOneSelected, onAccept).
      private static const INVERTED:Array = ["_setter_static_show_quests"];
      
      protected function flip(control:Object, value:*) : Boolean
      {
         var on:Boolean = Boolean(value);
         return INVERTED.indexOf(control.name) != -1 ? !on : on;
      }
      
      public function selectIndex(tabIndex:uint) : void
      {
         this.tabs.selectedIndex = tabIndex;
      }
      
      public function setSettings(tabIndex:uint, settings:Array) : void
      {
         this._content[tabIndex] = settings;
         if(tabIndex == this.tabs.selectedIndex)
         {
            this.create_labels(this.tabs.selectedIndex);
            this.create_content(this._content[this.tabs.selectedIndex]);
         }
      }
      
      public function hide() : void
      {
         var messageData:Object;
         this._renderer.close();
         this._keysWindow.close();
         this._weaponView.close();
         this._micTest.stop();
         if(this.btn_accept.enabled)
         {
            messageData = {
               text:_labels_dict["apply_changes_msg"],
               selectedIndex:this._lastIndex,
               onNo:this.contre_pass_hide,
               onYes:this.contre_pass_hide,
               label_ok:_labels_dict["button_ok"],
               label_cancel:_labels_dict["button_cancel"]
            };
            Message.showMessage("applySettings",messageData,true);
         }
         else
         {
            visible = false;
         }
      }
      
      public function setLabels(labelList:Array) : void
      {
         _labels_dict = new Dictionary();
         _labels = labelList;
         var tabLabels:Array = new Array();
         var tabCount:int = 1;
         var i:int = 0;
         var tabIndex:int;
         while(i < labelList.length)
         {
            trace("setLabels::",labelList[i].name,labelList[i].label);
            _labels_dict[labelList[i].name] = labelList[i].label;
            if(labelList[i].name == "settings_label")
            {
               this.textFieldLabel.text = labelList[i].label;
            }
            else if(labelList[i].name == "button_apply")
            {
               this.btn_accept.label = labelList[i].label;
            }
            else if(labelList[i].name == "button_exit")
            {
               _exitLabel = labelList[i].label;
               this.btn_cancel.label = labelList[i].label;
            }
            else if(labelList[i].name == "button_cancel")
            {
               _cancelLabel = labelList[i].label;
               this.btn_cancel.label = labelList[i].label;
            }
            else
            {
               tabIndex = this._tabs_map.indexOf(labelList[i].name);
               if(tabIndex != -1)
               {
                  tabLabels[tabIndex] = labelList[i].label;
                  tabCount += 1;
               }
            }
            i++;
         }
         this.tabs.dataProvider = new DataProvider(tabLabels);
         this.tabs.selectedIndex = 0;
         this.create_labels(this.tabs.selectedIndex == -1 ? 0 : (this.tabs.selectedIndex));
      }
      
      public function create_labels(tabIndex:uint) : void
      {
         if(!this._labels_map[tabIndex])
         {
            return;
         }
         var i:int = 0;
         var j:int;
         var target:Object;
         while(i < this._labels_map[tabIndex].length)
         {
            for(j = 0; j < this._labels.length; j++)
            {
               if(this._labels[j].name == this._labels_map[tabIndex][i])
               {
                  target = this.settings_content[this._labels_map[tabIndex][i]];
                  if(!target)
                  {
                     continue;
                  }
                  {
                     if(target is TextField)
                     {
                        target.text = this._labels[j].label;
                     }
                     else if(target is Button)
                     {
                        target.label = this._labels[j].label;
                     }
                  }
               }
            }
            i++;
         }
      }
      
      protected function applyKeys() : void
      {
         var i:uint;
         if(this._keys)
         {
            if(this.settings_content.keysLobby)
            {
               this.settings_content.keysLobby.dataProvider = new DataProvider();
            }
            if(this.settings_content.keysChat)
            {
               this.settings_content.keysChat.dataProvider = new DataProvider();
            }
            if(this.settings_content.keysGame)
            {
               this.settings_content.keysGame.dataProvider = new DataProvider();
            }
            i = 0;
            while(i < this._keys.length)
            {
               if(this._keys[i].group_id == KeyBindGroup.LOBBY && this.settings_content.keysLobby)
               {
                  this.settings_content.keysLobby.dataProvider.push(this._keys[i]);
               }
               else if(this._keys[i].group_id == KeyBindGroup.CHAT && this.settings_content.keysChat)
               {
                  this.settings_content.keysChat.dataProvider.push(this._keys[i]);
               }
               else if(this.settings_content.keysGame)
               {
                  this.settings_content.keysGame.dataProvider.push(this._keys[i]);
               }
               i++;
            }
            if(this.settings_content.keysChat)
            {
               this.settings_content.keysChat.height = this.settings_content.keysChat.dataProvider.length * this.settings_content.keysChat.rowHeight;
            }
            if(this.settings_content.keysLobby)
            {
               this.settings_content.keysLobby.height = this.settings_content.keysLobby.dataProvider.length * this.settings_content.keysLobby.rowHeight;
            }
            this._keysWindow.rows(this._keys);
            // the chat's rows decide where its group stands in the right column
            this.layoutControls();
         }
      }
      
      protected function onAccept(event:Event) : void
      {
         var control:Object;
         var elementIndex:int;
         var newValue:Object;
         trace("ST:onAccept");
         for(control in this._changed)
         {
            if(this._changed[control])
            {
               this._changed[control] = 0;
               if(control == this._language.menu)
               {
                  this._language.save();
               }
               else if(control == this._crosshair.menu)
               {
                  this._crosshair.save();
               }
               else if(control == this._hitMarkers.menu)
               {
                  this._hitMarkers.save();
               }
               else if(control == this._fov.slider)
               {
                  this._fov.save();
               }
               else if(control == this._holdTime.slider)
               {
                  this._holdTime.save();
               }
               else if(this.aimOf(control) != null)
               {
                  this.aimOf(control).save();
               }
               else if(this._accel.controls.indexOf(control) >= 0)
               {
                  this._accel.save();
               }
               else if(this._weaponView.controls.indexOf(control) >= 0)
               {
                  this._weaponView.save();
               }
               else if(control == this._mouse.check.box || control == this._mouse.slider)
               {
                  this._mouse.save();
               }
               else if(control == this._renderer.menu)
               {
                  this._renderer.save();
               }
               else if(control == this._microphone.menu)
               {
                  this._microphone.save();
               }
               else if(this.checkOf(control) != null)
               {
                  this.checkOf(control).save();
               }
               elementIndex = (this._element_map[this.tabs.selectedIndex].indexOf(control.name));
               if(elementIndex != -1)
               {
                  if(control is OptionSlider || control is OptionStepper || control is DropdownMenu)
                  {
                     newValue = control.selectedIndex;
                  }
                  else if(control is CheckBoxMultiline)
                  {
                     newValue = uint(this.flip(control,control.selected));
                  }
                  else if(false || control is ListItemRenderer)
                  {
                     newValue = control.data.key;
                  }
                  if(this._content_values[this.tabs.selectedIndex])
                  {
                     this._content_values[this.tabs.selectedIndex][elementIndex] = newValue;
                  }
               }
            }
         }
         _changes = 0;
         this.btn_accept.enabled = false;
         this.btn_cancel.label = this._exitLabel;
         this.showRestart();
         if(this.tabs.selectedIndex != -1)
         {
            this.update_values(this.tabs.selectedIndex);
            ExternalInterface.call("accept_changes",this.tabs.selectedIndex);
         }
      }
      
      protected function onCancel(event:Event) : void
      {
         var control:Object;
         if(!this._changes)
         {
            this.onExit(event);
         }
         for(control in this._changed)
         {
            this._changed[control] = 0;
         }
         this._language.revert();
         for each(var option:SrpCheckOption in this.checkOptions())
         {
            option.revert();
         }
         this._crosshair.revert();
         this._hitMarkers.revert();
         this._mouse.revert();
         this._fov.revert();
         this._holdTime.revert();
         for each(var aim:SrpMouseSlider in this._aims)
         {
            aim.revert();
         }
         this._accel.revert();
         this._weaponView.revert();
         this._renderer.revert();
         this._microphone.revert();
         this.btn_accept.enabled = false;
         this.btn_cancel.label = this._exitLabel;
         _changes = 0;
         ExternalInterface.call("cancel_changes",this.tabs.selectedIndex);
      }
      
      protected function onExit(event:Event) : void
      {
         parent["action_select"].visible = true;
         this.hide();
      }
      
      override protected function configUI() : void
      {
         this.btn_accept.enabled = false;
         this.btn_cancel.label = this._exitLabel;
         var g:Graphics = this.bottomContainer.graphics;
         g.beginFill(0,0.7);
         g.drawRect(0,0,this.bottomContainer.width / this.bottomContainer.scaleX,this.bottomContainer.height / this.bottomContainer.scaleY);
         g.endFill();
         this.bottomContainer.tiledSprite.setTile(new HintLinePattern());
         this._labels_map[0] = ["s_friends","s_cross","s_chat","s_minimap","s_minimap_position","s_quest_propgress"];
         this._labels_map[1] = ["s_lobby","s_chat_keys","s_game","button_default_controls"];
         this._labels_map[2] = ["graphic","button_default_video","button_optimal_video","adjust_gamma"];
         this._labels_map[3] = ["s_sound_volume","s_voice_chat"];
         _changes = 0;
         this.btn_close.addEventListener(ButtonEvent.CLICK,this.onExit);
         this.btn_cancel.addEventListener(ButtonEvent.CLICK,this.onCancel);
         this.btn_accept.addEventListener(ButtonEvent.CLICK,this.onAccept);
         this._element_map[0] = ["_setter_invite","_setter_message","_set_censure","_only_friends","_no_in_batle","_hide_spam","theCross","_setter_static_cross","_setter_static_minimap","_setter_static_minimap_position","_setter_static_show_quests","_slider_quest_alpha","_setter_static_use_seed","_upload_speed","_setter_kill_cross","_setter_static_allow_statistics"];
         this._element_map[1] = ["_setter_inverse_mouse","_slider_mouse_sens","_default_button","keysLobby","keysChat","keysGame"];
         // index 7, the video options' "FOV" (the original's dead "fov" again): no control; the field of
         // view is the gameplay tab's (SrpFieldOfView, patch 83's uro_fov)
         this._element_map[2] = ["_select_monitor","_fscr_resolution","_fullscreen","_vsync","_antialias","_filtering","gamma_option","","_overall_graphics","_texture_q","_geometry_q","_shadow_q","_lighting_q","_water_q","_decorations","_post_process","_ao_q","_particples_q","_motion_blur","_distance_detail"];
         this._element_map[3] = ["_total_volume","_game_volume","_sound_volume","_sound_сhat","_use_mik","_mic_sens","_ptt"];
         this._hudGroup = new SrpCheckGroup(this.settings_content,this.settings_content.s_friends,HUD_OPTIONS);
         this._tankAutostart = new SrpCheckOption(this.settings_content,"srp_tank_autostart",0,0);
         this._perfReadout = new SrpCheckOption(this.settings_content,"srp_perf_readout",0,0,SrpVideoTab.VIDEO_FRAME);
         for each(var option:SrpCheckOption in this.checkOptions())
         {
            this._changed[option.box] = 0;
            option.box.addEventListener(Event.SELECT,this.onCheckSelect);
         }
         this._crosshair = new SrpCrosshairChoice(this.settings_content);
         this._changed[this._crosshair.menu] = 0;
         this._crosshair.menu.addEventListener(ListEvent.INDEX_CHANGE,this.onCrosshairPick);
         this._hitMarkers = new SrpHitMarkerChoice(this.settings_content);
         this._changed[this._hitMarkers.menu] = 0;
         this._hitMarkers.menu.addEventListener(ListEvent.INDEX_CHANGE,this.hitMarkersChanged);
         this._mouse = new SrpMouseVertical(this.settings_content);
         this._changed[this._mouse.check.box] = 0;
         this._changed[this._mouse.slider] = 0;
         this._fov = new SrpFieldOfView(this.settings_content);
         this._changed[this._fov.slider] = 0;
         this._fov.slider.addEventListener(IndexEvent.INDEX_CHANGE,this.fovChanged);
         this._holdTime = new SrpHoldTime(this.settings_content);
         this._changed[this._holdTime.slider] = 0;
         this._holdTime.slider.addEventListener(IndexEvent.INDEX_CHANGE,this.holdTimeChanged);
         this._aims = [new SrpMouseSlider(this.settings_content,"srp_mouse_aim",0.05,SrpMouseSlider.times),
            new SrpMouseSlider(this.settings_content,"srp_mouse_scope",0.05,SrpMouseSlider.times)];
         for each(var aimSlider:SrpMouseSlider in this._aims)
         {
            this._changed[aimSlider.slider] = 0;
            aimSlider.slider.addEventListener(IndexEvent.INDEX_CHANGE,this.aimChanged);
         }
         this._accel = new SrpAccel(this.settings_content);
         for each(var accelControl:Object in this._accel.controls)
         {
            this._changed[accelControl] = 0;
            accelControl.addEventListener(IndexEvent.INDEX_CHANGE,this.accelChanged);
         }
         this._weaponView = new SrpWeaponView(this.settings_content);
         addChild(this._weaponView);
         // its preview's world at the World FOV slider's value (pending too)
         this._weaponView.worldFov = function():Number
         {
            return _fov.slider.visible ? _fov.slider.selectedIndex : 65;
         };
         // its Apply: the window's own Apply button's look and label; what it saved no longer pending here
         this._weaponView.applyFrom = function():Object
         {
            return btn_accept;
         };
         this._weaponView.applied = function():void
         {
            weaponViewChanged(null);
         };
         // its Close: the window's own Cancel/Exit button's look
         this._weaponView.closeFrom = function():Object
         {
            return btn_cancel;
         };
         for each(var weaponControl:Object in this._weaponView.controls)
         {
            this._changed[weaponControl] = 0;
            weaponControl.addEventListener(weaponControl == this._weaponView.box ? Event.SELECT : IndexEvent.INDEX_CHANGE,
               this.weaponViewChanged);
         }
         this._micTest = new SrpMicTest(this.settings_content);
         this._microphone = new SrpMicrophone(this.settings_content);
         this._changed[this._microphone.menu] = 0;
         this._microphone.menu.addEventListener(ListEvent.INDEX_CHANGE,this.microphoneChanged);
         this._mouse.check.box.addEventListener(Event.SELECT,this.mouseChanged);
         this._mouse.slider.addEventListener(IndexEvent.INDEX_CHANGE,this.mouseChanged);
         this._renderer = new SrpRendererChoice(this.settings_content);
         this._changed[this._renderer.menu] = 0;
         this._renderer.listen(this.rendererChanged);
         this._language = new SrpLanguage(this.settings_content,this.settings_content.s_friends);
         this._changed[this._language.menu] = 0;
         this._language.menu.addEventListener(ListEvent.INDEX_CHANGE,this.languageChanged);
         // the restart note under Apply (the windows of Key bindings and Weapon view over it)
         var format:TextFormat = SrpLanguage.noteFormat(this.settings_content);
         format.align = TextFormatAlign.RIGHT;
         var left:Number = this.bottomContainer.x + RESTART_GAP;
         this._restartNote = SrpLanguage.text(format,this.btn_accept.x - RESTART_GAP - left,0);
         this._restartNote.name = "_srp_restart_note";
         this._restartNote.wordWrap = this._restartNote.multiline = true;
         this._restartNote.alpha = 0.7;
         this._restartNote.x = left;
         this._restartNote.visible = false;
         addChildAt(this._restartNote,getChildIndex(this.btn_accept));
         this._keysWindow = new SrpKeysWindow(this.settings_content);
         addChild(this._keysWindow);
         // Key hold time in the Bindings window, beside the keys it is about
         this._keysWindow.holdTime = this._holdTime.slider;
         this._changed[this._keysWindow] = 0;
         this.tabs.addEventListener(IndexEvent.INDEX_CHANGE,this.takeAction);
      }
      
      protected function create_content(settings:Array) : void
      {
         this._hudGroup.place();
         this._tankAutostart.place();
         this._perfReadout.place();
         this._mouse.place();
         this._fov.place();
         this._holdTime.place();
         for each(var aim:SrpMouseSlider in this._aims)
         {
            aim.place();
         }
         this._accel.place();
         // Default settings (the tab's own button; the exe gives the rows their default keys and the holds
         // none, for Apply): the hold time's and patch 112's sliders' defaults too
         if(this.settings_content.currentFrame == KEYS_TAB + 1 && this.settings_content.button_default_controls)
         {
            this.settings_content.button_default_controls.addEventListener(ButtonEvent.CLICK,this.controlsDefault,false,0,true);
         }
         this._weaponView.place();
         this._micTest.place();
         this._keysWindow.place();
         this._microphone.place();
         // The renderer requests the translated tips synchronously. Create
         // the distance picker before the first reply reaches setHudTexts.
         SrpDistanceDetail.apply(this);
         this._renderer.place();
         this._language.place();
         var key:Object;
         var tabIndex:uint;
         var i:int;
         var control:*;
         var setting:Object;
         var items:Array;
         var j:int;
         var source:Object;
         var field:String;
         if(!settings)
         {
            return;
         }
         for(key in this._elements)
         {
            delete this._elements[key];
         }
         _elements = new Dictionary();
         tabIndex = (this.tabs.selectedIndex);
         i = 0;
         while(i < settings.length)
         {
            control = this.settings_content[this._element_map[this.tabs.selectedIndex][i]];
            if(control)
            {
               setting = settings[i];
               this._setters[control] = setting.setter;
               if(setting)
               {
                  control.label = setting.label;
               }
               if(setting.dataProvider && ((!(setting.dataProvider is Array)) || setting.dataProvider is Array && setting.dataProvider.length))
               {
                  if(control is OptionSlider)
                  {
                     control.dataProvider = setting.dataProvider;
                  }
                  else
                  {
                     items = new Array();
                     j = 0;
                     while(j < setting.dataProvider.length)
                     {
                        if(!(setting.dataProvider[j] is String))
                        {
                           items[j] = new Object();
                           source = setting.dataProvider[j];
                           for(field in source)
                           {
                              items[j][field] = source[field];
                           }
                        }
                        else
                        {
                           items[j] = setting.dataProvider[j];
                        }
                        j++;
                     }
                     if(control is DropdownMenu)
                     {
                        control.enabled = items.length > 1;
                     }
                     control.dataProvider = new DataProvider(items);
                  }
               }
               else if(setting && setting.data)
               {
                  control.data = setting.data;
               }
               if(control is DropdownMenu)
               {
                  control.addEventListener(ListEvent.INDEX_CHANGE,this.someOneChangedIndex);
               }
               else if(control is TileList)
               {
                  control.addEventListener(Event.CHANGE,this.someOneChangedData);
               }
               else if(control is OptionSlider || control is OptionStepper)
               {
                  control.addEventListener(IndexEvent.INDEX_CHANGE,this.someOneChangedIndex);
               }
               else if(control is CheckBoxMultiline)
               {
                  control.addEventListener(Event.SELECT,this.someOneSelected);
               }
               if(control is UIComponent)
               {
                  control.invalidateData();
               }
            }
            i++;
         }
         // The options the exe patches give a variable: "Hide chat in match" (option 4 of the
         // gameplay tab, patch 58, docs/notes/match-hud-options.md), "Disable voice chat" (its
         // option 5) and "Use microphone" (the sound tab's 4; patch 66, docs/notes/voice-chat.md).
         // The timeline enables them where it makes the checkboxes (settingsTabs_15); again here,
         // after the tab's settings are bound.
         var live:Array = ["_no_in_batle","_hide_spam","_use_mik"];
         var optionName:String;
         var option:UIComponent;
         for each(optionName in live)
         {
            option = this.settings_content[optionName] as UIComponent;
            if(option)
            {
               option.enabled = true;
            }
         }
         // The sound tab's stock "PTT" checkbox (its option 6, s_ptt_button: the stock game's
         // push-to-talk or open microphone switch) is never shown: voice is push-to-talk only and
         // the option names no variable, so it did nothing, greyed (the owner, 2026-11-14: "let's
         // remove the button then"). The exe's options still bind it by name: it stays in the
         // timeline, hidden after each bind. The push-to-talk key is the Controls tab's.
         var ptt:DisplayObject = this.settings_content["_ptt"] as DisplayObject;
         if(ptt)
         {
            ptt.visible = false;
         }
         // Nor is the sound tab's stock "Microphone sensitivity" slider (its option 5, s_mic_sens):
         // every listener's game brings each speaker to one loudness itself, so the slider moved
         // nothing anyone heard (the owner, 2026-11-16: "if you are sure sensitivity option now
         // doesn't matter, remove it"). The exe registers no variable of its name any more; it
         // stays in the timeline, hidden after each bind, and marks the voice column's place.
         var sensitivity:DisplayObject = this.settings_content["_mic_sens"] as DisplayObject;
         if(sensitivity)
         {
            sensitivity.visible = false;
         }
         SrpVideoTab.finish(this,this._renderer);
         SrpDistanceDetail.finish(this);
         this.placePerfReadout();
         // the HUD group, after the tab's settings are bound (their labels set); the crosshair list
         // over the hit marker list under it, so it opens over it
         this._hitMarkers.place();
         this._crosshair.place();
         this.applyHudTexts();
         this.layoutGameplay();
         this._mouse.bind();
         this.layoutControls();
         this.layoutVoice();
      }
      
      // Between the Microphone list and the "Test microphone" button under it.
      private static const VOICE_GAP:Number = 12;
      
      // The sound tab's voice column under "Use microphone", the stock sensitivity slider and PTT
      // checkbox hidden: in the slider's place the Microphone list, its label where the slider's was
      // and in its look, the list where the slider's bar was, then the "Test microphone" button (in
      // the label's place while the list is not shown: no voice DLL).
      protected function layoutVoice() : void
      {
         var c:MovieClip = this.settings_content;
         var sensitivity:OptionSlider = c.currentFrame == 4 ? c["_mic_sens"] as OptionSlider : null;
         if(!sensitivity)
         {
            return;
         }
         var top:Number = sensitivity.y + sensitivity.textField.y;
         if(this._microphone.menu.visible)
         {
            top = VOICE_GAP + this._microphone.layout(sensitivity.textField,sensitivity.x,top,sensitivity.slider.y - sensitivity.textField.y,sensitivity.getBounds(c).right - sensitivity.x);
         }
         this._micTest.layout(top);
      }
      
      protected function someOneSelected(event:Event) : void
      {
         var elementIndex:int;
         if(this._setters[event.target] && !this._ignoreChange)
         {
            event.target.selected = this.flip(event.target,this._setters[event.target](this.flip(event.target,event.target.selected)));
            elementIndex = (this._element_map[this.tabs.selectedIndex].indexOf(event.target.name));
            this._content_values[this.tabs.selectedIndex][elementIndex] = event.target.selectedIndex;
         }
         if(this.flip(event.target,event.target.selected) != Boolean(this._elements[event.target]))
         {
            if(this._changed[event.target] != 1)
            {
               this._changed[event.target] = 1;
               _changes += 1;
            }
         }
         else if(this._changed[event.target] != 0)
         {
            this._changed[event.target] = 0;
            _changes -= 1;
         }
         this.checkButtons();
      }
      
      protected function someOneChangedIndex(event:Event) : void
      {
         var elementIndex:int;
         if(this._setters[event.target] && !this._ignoreChange)
         {
            event.target.selectedIndex = this._setters[event.target](event.target.selectedIndex);
            elementIndex = (this._element_map[this.tabs.selectedIndex].indexOf(event.target.name));
            this._content_values[this.tabs.selectedIndex][elementIndex] = event.target.selectedIndex;
            // The native preset callback queues the distance picker last.
            // Finish its label and pending value in the same frame as the preset.
            if(event.target == this.settings_content["_overall_graphics"] && this.settings_content["_distance_detail"])
            {
               this.settings_content["_distance_detail"].validateNow();
               this._renderer.occlusion.applyPreset(event.target.selectedIndex);
            }
         }
         if(event.target.selectedIndex != this._elements[event.target])
         {
            if(this._changed[event.target] != 1)
            {
               this._changed[event.target] = 1;
               _changes += 1;
            }
         }
         else if(this._changed[event.target] != 0)
         {
            this._changed[event.target] = 0;
            _changes -= 1;
         }
         this.checkButtons();
      }
      
      protected function someOneChangedData(event:Event) : void
      {
         if(this._setters[event.target] && !this._ignoreChange)
         {
            event.target.data.key = this._setters[event.target](uint(event.target.data.key));
         }
         if(event.target.data.key != event.target.data.defKey || event.target.data.toggle != event.target.data.defToggle)
         {
            if(this._changed[event.target] != 1)
            {
               this._changed[event.target] = 1;
               _changes += 1;
            }
         }
         else if(this._changed[event.target] != 0)
         {
            this._changed[event.target] = 0;
            _changes -= 1;
         }
         this.checkButtons();
      }
      
      // A Language pick counts as the change of an option: it is pending while
      // the selected language is not the saved one.
      protected function languageChanged(event:Event) : void
      {
         this.listChanged(this._language.menu,this._language.pending);
      }
      
      // Esc: the Key bindings window, the Weapon view window or the Vulkan options' panel closed, when it is open (MainMenu closes
      // the Settings window otherwise).
      public function closePanel() : Boolean
      {
         return this._keysWindow.close() || this._weaponView.close() || this._renderer.close();
      }
      
      // A Renderer pick or a Vulkan option changed, the same way.
      protected function rendererChanged(event:Event) : void
      {
         this.listChanged(this._renderer.menu,this._renderer.pending);
      }
      
      // A Microphone pick, the same way.
      protected function microphoneChanged(event:Event) : void
      {
         this.listChanged(this._microphone.menu,this._microphone.pending);
      }
      
      // A move of the field of view slider, the same way.
      protected function fovChanged(event:Event) : void
      {
         this.listChanged(this._fov.slider,this._fov.pending);
         this._weaponView.refresh();
      }

      // A move of the key hold time slider, the same way.
      protected function holdTimeChanged(event:Event) : void
      {
         this.listChanged(this._holdTime.slider,this._holdTime.pending);
      }

      // A move or a typed value of the aim or the scope sensitivity, each pending while it is not the saved
      // value.
      protected function aimChanged(event:Event) : void
      {
         for each(var aim:SrpMouseSlider in this._aims)
         {
            this.listChanged(aim.slider,aim.pending);
         }
      }

      // The aim slider of the exe's setting `name`, or null.
      protected function aimNamed(name:String) : SrpMouseSlider
      {
         for each(var aim:SrpMouseSlider in this._aims)
         {
            if(aim.name == name)
            {
               return aim;
            }
         }
         return null;
      }

      // The aim slider whose control `control` is, or null.
      protected function aimOf(control:Object) : SrpMouseSlider
      {
         for each(var aim:SrpMouseSlider in this._aims)
         {
            if(aim.slider == control)
            {
               return aim;
            }
         }
         return null;
      }

      // A move or a typed value of the acceleration or its limit, each pending while it is not the saved value.
      protected function accelChanged(event:Event) : void
      {
         for each(var control:Object in this._accel.controls)
         {
            this.listChanged(control,this._accel.pending(control));
         }
      }

      // The tab's Default settings pressed (the exe's callback, 0x1FF854, resets the key bindings alone:
      // key_binder::set_default_controls): the hold time's default and patch 112's sliders' (aim and scope
      // x1.00, acceleration off from rest, its limit x2.00), for Apply. The stock Mouse sensitivity stays as it is,
      // and so does the vertical one.
      protected function controlsDefault(event:Event) : void
      {
         this._holdTime.toDefault();
         for each(var aim:SrpMouseSlider in this._aims)
         {
            aim.toDefault();
         }
         this._accel.toDefault();
         this.holdTimeChanged(null);
         this.aimChanged(null);
         this.accelChanged(null);
      }

      // A move or a toggle of the weapon view's, each control pending while it is not the saved value.
      protected function weaponViewChanged(event:Event) : void
      {
         for each(var control:Object in this._weaponView.controls)
         {
            this.listChanged(control,this._weaponView.pending(control));
         }
      }

      // One of srp's lists (or the field of view slider) counts as a changed option while `pending`.
      protected function listChanged(menu:Object, pending:Boolean) : void
      {
         if(pending)
         {
            if(this._changed[menu] != 1)
            {
               this._changed[menu] = 1;
               _changes += 1;
            }
         }
         else if(this._changed[menu] == 1)
         {
            this._changed[menu] = 0;
            _changes -= 1;
         }
         this.checkButtons();
      }
      
      // The gameplay tab's groups in its two columns, each group's heading over its controls, at the
      // tab's own spacing (the timeline's, read once): on the left "Friends:" and the Language choice;
      // on the right srp's "HUD:" group: the crosshair list (Dynamic, Static, Hidden), the hit
      // marker list (All, Kill marker only, Hidden), Hide player scores, then the stock quest progress checkbox (shown as "Hide quests")
      // and the stock minimap controls ("Static minimap", the minimap position list), moved here with
      // their own bindings. Not shown: the stock "Crosshair:" and "Quest progress:" headings, the
      // static crosshair checkbox (the crosshair list sets it) and the quest progress transparency
      // slider (its value stays as the exe gives it). The bottom panel (the seeding and statistics
      // options', hidden) is not shown there: the columns run on over it.
      protected function layoutGameplay() : void
      {
         var c:MovieClip = this.settings_content;
         if(c.currentFrame != 1)
         {
            // the other tabs keep their bottom panel (the timeline may keep one instance across frames)
            if(c.bottomContainer != null)
            {
               c.bottomContainer.visible = true;
            }
            return;
         }
         var space:Object = this._gameplaySpacing;
         if(space == null)
         {
            // from the timeline's own places, before anything is moved
            space = {"leftFirst":c._setter_invite.y - c.s_friends.y,"step":c._setter_message.y - c._setter_invite.y,
               "rightFirst":c._setter_static_cross.y - c.s_cross.y,
               "gap":c.s_quest_propgress.y - c._setter_static_minimap_position.y,
               "dropdown":c._setter_static_minimap_position.y - c._setter_static_minimap.y,
               "dropdownX":c._setter_static_minimap_position.x - c._setter_static_minimap.x,
               "top":c.s_friends.y,
               "leftHeading":c.s_friends.x,"leftControl":c._setter_invite.x,
               "rightHeading":c.s_cross.x,"rightControl":c._setter_static_cross.x};
            _gameplaySpacing = space;
         }
         // the left column: Friends (as the timeline has it), then Language, then the tank's checkbox
         this._language.layout(c.s_friends,space.leftHeading,space.leftControl + space.dropdownX,
            c._hide_spam.y + space.gap,space.leftFirst);
         // a step under the list, as a checkbox under a list (the HUD group's)
         var tank:CheckBoxSkinned = this._tankAutostart.box;
         tank.x = space.leftControl;
         tank.y = this._language.menu.y + space.step;
         // the right column: the HUD group, each row a step under the last (a list under a checkbox
         // as the minimap's is), a list one further right as the timeline has them; the map's rows
         // (Names on map, Names on minimap, Static minimap, the minimap position list) last
         this._hudGroup.layout(c.s_friends,space.rightHeading,space.top);
         var rows:Array = [this._crosshair.menu,this._hitMarkers.menu];
         for each(var option:SrpCheckOption in this._hudGroup.options)
         {
            if(MAP_OPTIONS.indexOf(option.name) < 0)
            {
               rows.push(option.box);
            }
         }
         rows.push(c._setter_static_show_quests);
         for each(var mapOption:String in MAP_OPTIONS)
         {
            rows.push(this._hudGroup.option(mapOption).box);
         }
         rows.push(c._setter_static_minimap,c._setter_static_minimap_position);
         var y:Number = space.top + space.rightFirst;
         for(var i:int = 0; i < rows.length; i++)
         {
            var list:Boolean = rows[i] is DropdownMenu;
            if(i > 0)
            {
               // a list under a checkbox as the minimap's is; under a list a step, as a checkbox is
               y += list && !(rows[i - 1] is DropdownMenu) ? space.dropdown : space.step;
            }
            rows[i].x = space.rightControl + (list ? space.dropdownX : 0);
            rows[i].y = y;
         }
         // then the field of view, a group of its own: its label a heading as the others (their
         // look), at the column's headings' x the tab's gap under the minimap list, the slider under it
         this._fov.layout(c.s_friends,space.rightHeading,c._setter_static_minimap_position.y + space.gap);
         // then the weapon view's button (the tab's standard one) centred between the field of view's slider and the
         // window's bottom (the HUD rows above leave no room for a gap), at the right controls' x; its window's labels
         // in the headings' look, as the field of view's
         var fovBottom:Number = this._fov.slider.getBounds(c).bottom;
         var windowBottom:Number = c.bottomContainer.getBounds(c).bottom;
         this._weaponView.layout(c.s_friends,space.rightControl,(fovBottom + windowBottom - this._weaponView.button.height) / 2);
         c.s_cross.visible = c._setter_static_cross.visible = false;
         c.s_quest_propgress.visible = c._slider_quest_alpha.visible = false;
         c.bottomContainer.visible = false;
      }
      
      // A pick in the crosshair list: Dynamic or Static is the stock checkbox's change; Hidden
      // picked or dropped is the list's own, pending while it is not the saved one.
      protected function onCrosshairPick(event:Event) : void
      {
         this._crosshair.pick();
         this.crosshairChanged(event);
      }
      
      protected function crosshairChanged(event:Event) : void
      {
         this.listChanged(this._crosshair.menu,this._crosshair.pending);
      }
      
      // A pick in the hit marker list: pending while it is not the saved one.
      protected function hitMarkersChanged(event:Event) : void
      {
         this.listChanged(this._hitMarkers.menu,this._hitMarkers.pending);
      }
      
      // A toggle of "Lock vertical sensitivity" or a move of its slider: each pending while it is
      // not the saved state.
      protected function mouseChanged(event:Event) : void
      {
         var pairs:Array = [[this._mouse.check.box,this._mouse.check.pending],[this._mouse.slider,this._mouse.verticalPending]];
         for each(var pair:Array in pairs)
         {
            if(pair[1])
            {
               if(this._changed[pair[0]] != 1)
               {
                  this._changed[pair[0]] = 1;
                  _changes += 1;
               }
            }
            else if(this._changed[pair[0]] == 1)
            {
               this._changed[pair[0]] = 0;
               _changes -= 1;
            }
         }
         this.checkButtons();
      }
      
      // The controls tab's left column: the stock Mouse sensitivity slider, then patch 112's "Lock vertical
      // sensitivity", "Vertical sensitivity", "Aim sensitivity" and "Scope sensitivity" under it, then Invert
      // mouse and the buttons, at the tab's own spacing (the timeline's, read once). The right column: the
      // lobby's keys and the mouse acceleration's group (SrpAccel); patch 258's "Key hold time" is the Bindings
      // window's (SrpKeysWindow). The chat's keys
      // go to the right column under the game's, whose list (it scrolls) ends where they begin (both hidden).
      protected static const GAME_LIST_GAP:Number = 4;

      // The controls tab's left column's right end (its divider), and Invert mouse to the buttons under it.
      protected static const LEFT_COLUMN_END:Number = 289;
      protected static const BUTTONS_GAP:Number = 18;

      // The right column: the lobby's keys' list to the mouse acceleration's heading under it.
      protected static const GROUP_GAP:Number = 12;

      protected function layoutControls() : void
      {
         var c:MovieClip = this.settings_content;
         if(c.currentFrame != KEYS_TAB + 1 || c._slider_mouse_sens == null)
         {
            return;
         }
         var space:Object = this._controlsSpacing;
         if(space == null)
         {
            space = {"slider":c._slider_mouse_sens.y,"box":c._setter_inverse_mouse.y - c._slider_mouse_sens.y,
               "boxX":c._setter_inverse_mouse.x,"heading":c.s_lobby.y - c._setter_inverse_mouse.y,
               "list":c.keysLobby.y - c.s_lobby.y,
               "chatList":c.keysChat.y - c.s_chat_keys.y,"headingX":c.s_chat_keys.x - c.keysChat.x,
               "bottom":c.keysGame.y + c.keysGame.height,
               "sliderTop":c._slider_mouse_sens.y - c._slider_mouse_sens.getBounds(c).top,
               "gap":c._setter_inverse_mouse.y - c._slider_mouse_sens.getBounds(c).bottom};
            _controlsSpacing = space;
         }
         var box:Object = this._mouse.check.box;
         var vertical:Object = this._mouse.slider;
         box.x = space.boxX;
         box.y = space.slider + space.box;
         // the vertical slider under the box as the box is under the main slider (its drawn label's
         // bottom to the slider's top)
         vertical.x = c._slider_mouse_sens.x;
         vertical.y = box.y + Math.max(box.textField.y + box.textField.textHeight + 4,26) + space.gap + space.sliderTop;
         // the aim and the scope sensitivity under the vertical slider (a bottom to the next label's top as
         // Invert mouse's to the main slider's), Invert mouse under the last of them
         var last:Object = vertical;
         for each(var aim:SrpMouseSlider in this._aims)
         {
            if(aim.visible)
            {
               aim.slider.x = c._slider_mouse_sens.x;
               aim.slider.y = last.getBounds(c).bottom + space.gap + space.sliderTop;
               last = aim.slider;
            }
         }
         c._setter_inverse_mouse.y = last.y + space.box;
         c.s_lobby.y = c._setter_inverse_mouse.y + space.heading;
         c.keysLobby.y = c.s_lobby.y + space.list;
         // the chat's keys at the right column's bottom (where the game's list ended), the game's list
         // over them; their rows as applyKeys sizes the list
         var chatRows:int = c.keysChat.dataProvider != null && c.keysChat.dataProvider.length > 0 ? c.keysChat.dataProvider.length : 3;
         c.keysChat.x = c.keysGame.x;
         c.keysChat.y = space.bottom - chatRows * c.keysChat.rowHeight;
         c.s_chat_keys.x = c.keysGame.x + space.headingX;
         c.s_chat_keys.y = c.keysChat.y - space.chatList;
         // the game's list is whole rows (its scroll bar is as tall as the list: a part of a row
         // left under the last one showed as room for one more; the owner, 2026-11-11): as many as
         // fit over the chat's heading, the gap to it the tab's own at most, GAME_LIST_GAP at least
         c.keysGame.height = Math.floor((c.s_chat_keys.y - GAME_LIST_GAP - c.keysGame.y) / c.keysGame.rowHeight) * c.keysGame.rowHeight;
         // the match's key bindings are the Bindings window's alone (the owner, 2026-11-23: "we don't need two"):
         // the tab's game and chat lists and their headings hidden, the Bindings button and Default settings in the
         // left column under Invert mouse ("both options can move to left"); the lobby's keys in the right column,
         // where the game's list was, for reading ("for lobby just have them on the right where they used to be",
         // "not bindable either way": its rows take no press nor focus). The exe still binds and fills the hidden
         // lists by name: they stay in the timeline.
         for each(var list:String in ["keysGame","keysChat","s_chat_keys","s_game"])
         {
            if(c[list] is DisplayObject)
            {
               DisplayObject(c[list]).visible = false;
            }
         }
         c.s_lobby.x = c.keysGame.x + space.headingX;
         c.s_lobby.y = c.keysGame.y;
         c.keysLobby.x = c.keysGame.x;
         c.keysLobby.y = c.s_lobby.y + space.list;
         c.keysLobby.mouseEnabled = c.keysLobby.mouseChildren = false;
         c.keysLobby.focusable = false;
         // the mouse acceleration in the right column under the lobby's keys (the left column has no room for it
         // above the window's bottom), its first label a heading as "Lobby:" is; Key hold time is the Bindings
         // window's
         this._accel.layout(c.s_lobby,c.s_lobby.x,c.keysLobby.y + c.keysLobby.height + GROUP_GAP,space.gap,space.sliderTop);
         var invert:Object = c._setter_inverse_mouse;
         var buttonsTop:Number = invert.y + Math.max(invert.textField.y + invert.textField.textHeight + 4,26);
         this._keysWindow.layout(c.button_default_controls,c._slider_mouse_sens.x,LEFT_COLUMN_END,buttonsTop + BUTTONS_GAP);
      }
      
      // The exe-kept checkboxes: the gameplay tab's HUD group's and the tank's, the Graphics tab's
      // performance readout.
      protected function checkOptions() : Array
      {
         return this._hudGroup.options.concat([this._tankAutostart,this._perfReadout]);
      }

      // The checkbox of the exe's setting `name`, or null.
      protected function checkNamed(name:String) : SrpCheckOption
      {
         for each(var option:SrpCheckOption in this.checkOptions())
         {
            if(option.name == name)
            {
               return option;
            }
         }
         return null;
      }

      // Occlusion culling is the last quality row, just below Distance detail.
      // The render scale list and two checkboxes follow the quality rows.
      protected function placePerfReadout() : void
      {
         var c:Object = this.settings_content;
         var last:DisplayObject = c["_distance_detail"] as DisplayObject;
         if(last == null || c.currentFrame != SrpVideoTab.VIDEO_FRAME || c._fullscreen == null || c._vsync == null)
         {
            return;
         }
         this._perfReadout.box.x = last.x;
         var picker:DisplayObject = this._renderer.occlusion.picker;
         picker.x = last.x;
         picker.y = last.y + SrpDistanceDetail.ROW_STEP;
         picker.width = last.width;
         picker.height = last.height;
         this._renderer.renderScale.layout(last, picker.y + SrpDistanceDetail.ROW_STEP);
         this._perfReadout.box.y = this._renderer.renderScale.menu.y + this._renderer.renderScale.menu.height;
         this._renderer.lowLatency.box.x = last.x;
         this._renderer.lowLatency.box.y = this._perfReadout.box.y + c._vsync.y - c._fullscreen.y;
         this._renderer.effects.layout();
      }

      // The option of the gameplay tab whose checkbox `control` is, or null.
      protected function checkOf(control:Object) : SrpCheckOption
      {
         for each(var option:SrpCheckOption in this.checkOptions())
         {
            if(option.box == control)
            {
               return option;
            }
         }
         return null;
      }
      
      protected function onCheckSelect(event:Event) : void
      {
         this.checkChanged(this.checkOf(event.target));
      }
      
      // A toggle of a checkbox of the HUD group counts as the change of an option:
      // it is pending while the checkbox is not the saved state.
      protected function checkChanged(option:SrpCheckOption) : void
      {
         var box:CheckBoxSkinned = option.box;
         if(option.pending)
         {
            if(this._changed[box] != 1)
            {
               this._changed[box] = 1;
               _changes += 1;
            }
         }
         else if(this._changed[box] == 1)
         {
            this._changed[box] = 0;
            _changes -= 1;
         }
         this.checkButtons();
      }
      
      protected function checkButtons() : void
      {
         if(!this._changes)
         {
            this.btn_accept.enabled = false;
            this.btn_cancel.label = this._exitLabel;
         }
         else
         {
            this.btn_accept.enabled = true;
            this.btn_cancel.label = this._cancelLabel;
         }
      }
      
      protected function update_value(tabIndex:uint, elementId:uint, isBaseline:Boolean = false) : void
      {
         var control:* = this.settings_content[this._element_map[tabIndex][elementId]];
         var value:Object;
         var ignoring:Boolean;
         if(control && this._content_values[tabIndex][elementId] != undefined)
         {
            value = this._content_values[tabIndex][elementId];
            if(isBaseline)
            {
               this._elements[control] = value;
            }
            if(control is OptionSlider || control is OptionStepper || control is DropdownMenu)
            {
               if(isBaseline || this._changed[control] == undefined)
               {
                  this._changed[control] = 0;
               }
               if(isBaseline && control is OptionSlider)
               {
                  control.defaultValue = value;
               }
               control.selectedIndex = value;
               if(isBaseline && control is OptionStepper)
               {
                  // A stepper reports a set index from its next draw, which can come after
                  // endRender: draw it now, while the change is ignored, so the game's own
                  // value is never sent back (a preset click overwriting the saved rows).
                  ignoring = _ignoreChange;
                  _ignoreChange = true;
                  control.validateNow();
                  _ignoreChange = ignoring;
               }
            }
            else if(control is CheckBoxMultiline)
            {
               if(isBaseline || this._changed[control] == undefined)
               {
                  this._changed[control] = 0;
               }
               control.selected = this.flip(control,value);
            }
            if(control is UIComponent)
            {
               control.invalidateData();
            }
         }
         // the locked vertical slider follows the main one, which a set value does not tell
         this._mouse.followMain();
      }
      
      protected function update_values(tabIndex:uint, isBaseline:Boolean = false) : void
      {
         if(!this._content_values[tabIndex])
         {
            return;
         }
         var i:int = 0;
         while(i < this._content_values[tabIndex].length)
         {
            this.update_value(tabIndex,i,isBaseline);
            i++;
         }
      }
      
      protected function contre_pass_hide() : void
      {
         this.contre_pass();
         visible = false;
      }
      
      protected function contre_pass() : void
      {
         _changes = 0;
         this._changed[this._language.menu] = 0;
         this._language.revert();
         for each(var option:SrpCheckOption in this.checkOptions())
         {
            this._changed[option.box] = 0;
            option.revert();
         }
         this._changed[this._crosshair.menu] = 0;
         this._crosshair.revert();
         this._changed[this._hitMarkers.menu] = 0;
         this._hitMarkers.revert();
         this._changed[this._mouse.check.box] = 0;
         this._changed[this._mouse.slider] = 0;
         this._mouse.revert();
         this._changed[this._fov.slider] = 0;
         this._fov.revert();
         this._changed[this._holdTime.slider] = 0;
         this._holdTime.revert();
         this._changed[this._keysWindow] = 0;
         for each(var weaponControl:Object in this._weaponView.controls)
         {
            this._changed[weaponControl] = 0;
         }
         this._weaponView.revert();
         this._changed[this._renderer.menu] = 0;
         this._renderer.revert();
         this._changed[this._microphone.menu] = 0;
         this._microphone.revert();
         this.checkButtons();
         this.settings_content.gotoAndStop(this.tabs.selectedIndex + 1);
         this.create_labels(this.tabs.selectedIndex);
         this.create_content(this._content[this.tabs.selectedIndex]);
         if(this.tabs.selectedIndex == KEYS_TAB)
         {
            this.applyKeys();
         }
         this.update_values(this.tabs.selectedIndex,true);
      }
      
      protected function takeAction(event:IndexEvent) : void
      {
         var messageData:Object;
         ExternalInterface.call("options_tab_changed",uint(event.index));
         if(this.btn_accept.enabled)
         {
            messageData = {
               text:_labels_dict["apply_changes_msg"],
               selectedIndex:this._lastIndex,
               onNo:this.contre_pass,
               onYes:this.contre_pass,
               label_ok:_labels_dict["button_ok"],
               label_cancel:_labels_dict["button_cancel"]
            };
            Message.showMessage("applySettings",messageData,true);
         }
         else
         {
            this.settings_content.gotoAndStop(event.index + 1);
         }
         this.create_labels(event.index == -1 ? 0 : this.tabs.selectedIndex);
         this.create_content(this._content[event.index == -1 ? 0 : this.tabs.selectedIndex]);
         _lastIndex = event.index;
         if(event.index == KEYS_TAB)
         {
            this.applyKeys();
         }
         _ignoreChange = true;
         this.update_values(event.index,true);
         addEventListener(Event.RENDER,this.endRender);
      }
      
      protected function endRender(event:Event) : void
      {
         _ignoreChange = false;
         removeEventListener(Event.RENDER,this.endRender);
      }
      
      protected function onRenderValues(event:Event) : void
      {
         this.update_values(this.tabs.selectedIndex,true);
         removeEventListener(Event.ENTER_FRAME,this.onRenderValues);
      }
   }
}

