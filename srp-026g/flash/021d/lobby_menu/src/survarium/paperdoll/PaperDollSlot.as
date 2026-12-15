package survarium.paperdoll
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import flash.text.TextFormatAlign;
   import scaleform.clik.constants.ConstrainMode;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.DragSlot;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.data.ListData;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.DragEvent;
   import scaleform.clik.events.SliderEvent;
   import scaleform.clik.interfaces.IListItemRenderer;
   import scaleform.clik.managers.DragManager;
   import scaleform.clik.utils.Constraints;
   import scaleform.gfx.MouseEventEx;
   import survarium.Util;
   import survarium.ammo.AmmoSlider;
   import survarium.controls.GangShop;
   import survarium.controls.Message;
   import survarium.controls.PlayerProfile;
   import survarium.data.LocalizationData;
   
   public class PaperDollSlot extends DragSlot implements IListItemRenderer
   {
      
      public static const DROP_IN:String = "dropIn";
      
      public static var onRelocate:Boolean = false;
      
      protected static var _relocateArray:Array = new Array();
      
      protected var _is_art:Boolean = false;
      
      protected var _highlighted_bad:Boolean = false;
      
      protected var _index:uint = 0;
      
      protected var _icon_index:uint = 0;
      
      protected var _icon:uint;
      
      protected var _owner:UIComponent;
      
      protected var _selectable:Boolean = true;
      
      protected var _selected:Boolean = false;
      
      protected var _highlighted:Boolean = false;
      
      protected var _label:String = "";
      
      public var weaponIcon:MovieClip;
      
      public var weaponIcon2:MovieClip;
      
      public var weaponIcon3:MovieClip;
      
      public var textField:TextField;
      
      public var _artifact:MovieClip;
      
      public var txtCount:TextField;
      
      public var top_icon:MovieClip;
      
      public var icon_sprite:MovieClip;
      
      public var background:MovieClip;
      
      public var pd_selected:Sprite;
      
      public var item_count:MovieClip;
      
      public var manufacturer_icon:MovieClip;
      
      public var item_count_unlock:AmmoSlider;
      
      public var hintModifiers:Button;
      
      public var slots1:MovieClip;
      
      public var slots2:MovieClip;
      
      public var modifierRank:MovieClip;
      
      protected var _doubleEnabled:Boolean = false;
      
      protected var statesHighlighted:String = "highlighted_";
      
      protected var statesHighlightedBad:String = "highlighted_bad_";
      
      public function PaperDollSlot()
      {
         super();
         _stateMap = {
            "up":["default"],
            "over":["over"],
            "down":["down"],
            "release":["release","over"],
            "out":["default","default"],
            "disabled":["disabled"],
            "selecting":["over"]
         };
         if(this.hintModifiers)
         {
            this.hintModifiers.tooltipRendererName = "SrvProfileTipRendererStyled";
         }
         if(this is PaperDollSlotQuick)
         {
            tooltipRendererName = "SrvProfileTipRendererHint";
         }
      }
      
      public static function getRelocateArray() : Array
      {
         return _relocateArray;
      }
      
      public function set doubleEnabled(param1:Boolean) : void
      {
         this._doubleEnabled = param1;
         invalidateData();
      }
      
      public function get owner() : UIComponent
      {
         return this._owner;
      }
      
      public function set owner(param1:UIComponent) : void
      {
         this._owner = param1;
      }
      
      public function set label(param1:String) : void
      {
         this._label = param1;
         invalidateData();
      }
      
      public function get selectable() : Boolean
      {
         return this._selectable;
      }
      
      public function set selectable(param1:Boolean) : void
      {
         this._selectable = param1;
      }
      
      public function get highlighted() : Boolean
      {
         return this._highlighted;
      }
      
      public function set highlighted(param1:Boolean) : void
      {
         this._highlighted = param1;
         if(!param1)
         {
            this._highlighted_bad = false;
         }
         if(enabled || param1)
         {
            this.setState("out");
         }
         else
         {
            this.setState("disabled");
         }
      }
      
      public function get iconIndex() : *
      {
         return this._icon_index;
      }
      
      public function set iconIndex(param1:*) : void
      {
         this._icon_index = param1;
         if(this.icon_sprite)
         {
            this.icon_sprite.gotoAndStop(param1);
         }
      }
      
      public function get selected() : Boolean
      {
         return this._selected;
      }
      
      public function set selected(param1:Boolean) : void
      {
         trace("PDS:selected::",param1,_data ? _data.name : "no_data",enabled);
         this._selected = param1;
         this.setState("up");
         if(this.pd_selected)
         {
            this.pd_selected.visible = false;
            invalidateState();
         }
      }
      
      public function set disabled(param1:Boolean) : void
      {
         enabled = !param1;
         if(param1 == true)
         {
            this.setState("disabled");
         }
         else
         {
            this.setState("out");
            gotoAndStop(1);
         }
      }
      
      public function get disabled() : Boolean
      {
         return !enabled;
      }
      
      override public function get data() : Object
      {
         return _data;
      }
      
      override public function set data(param1:Object) : void
      {
         if(Boolean(_data != param1) && Boolean(param1) && this.selected)
         {
            _data = param1;
            addEventListener(Event.RENDER,this.onResetClick);
         }
         else
         {
            _data = param1;
         }
         invalidateData();
         if(this.icon_sprite)
         {
            if(_data != null)
            {
               this.icon_sprite.visible = false;
            }
            else
            {
               this.icon_sprite.visible = true;
            }
         }
      }
      
      public function get index() : uint
      {
         return this._index;
      }
      
      public function set index(param1:uint) : void
      {
         this._index = param1;
         _descriptor = param1;
      }
      
      public function set artifact(param1:Boolean) : void
      {
         if(this._artifact)
         {
            this._artifact.visible = param1;
         }
         this._is_art = param1;
      }
      
      public function setListData(param1:ListData) : void
      {
         this.index = param1.index;
         this.selected = param1.selected;
      }
      
      public function setData(param1:Object) : void
      {
         this.data = param1;
      }
      
      public function dropSlot() : void
      {
         trace("PDS:drop_slot",this.data);
         if(!this.data)
         {
            return;
         }
         var _loc1_:PlayerProfile = this.parent.parent as PlayerProfile;
         var _loc2_:uint = uint(_data.id);
         var _loc3_:uint = _loc1_.profileId;
         var _loc4_:uint = uint(_data.dictId);
         var _loc5_:uint = 100;
         var _loc6_:Boolean = true;
         var _loc7_:Object = {
            "profile":_loc3_,
            "id":_loc2_,
            "dict_id":_loc4_,
            "sourceSlot":this.index,
            "targetSlot":_loc5_,
            "count":_data.condition_or_stack as uint
         };
         if(onRelocate == false)
         {
            _relocateArray = [_loc7_];
            _loc1_._relocateFunction(_relocateArray);
         }
         else
         {
            _relocateArray.push(_loc7_);
         }
         this.data = null;
      }
      
      public function tryFillAmmo(param1:Object = null) : Boolean
      {
         var pp:PlayerProfile;
         var trgID:uint;
         var id:uint = 0;
         var profile:uint = 0;
         var dict_id:uint = 0;
         var sourceSlot:uint = 0;
         var acceptDrop:Boolean = false;
         var caount:int = 0;
         var _max:uint = 0;
         var inv:Object = param1;
         var check_slot:Function = function(param1:String, param2:int, param3:int):Boolean
         {
            var _loc4_:int = 0;
            if(index == param3)
            {
               _loc4_ = 0;
               while(_loc4_ < _relocateArray.length)
               {
                  if(_relocateArray[_loc4_].id == inv.id)
                  {
                     return false;
                  }
                  _loc4_++;
               }
            }
            return true;
         };
         var pd:PaperDoll = parent as PaperDoll;
         var seek:Object = pd.current_relocate_object;
         if(!pd)
         {
            return false;
         }
         pp = this.parent.parent as PlayerProfile;
         trgID = 0;
         if(this.index == 8 || this.index == 9)
         {
            if(!check_slot("slotWpn1",8,9))
            {
               return false;
            }
         }
         else if(!check_slot("slotWpn2",11,12))
         {
            return false;
         }
         trgID = uint(seek.dict_id);
         if(pd.getPair(inv.dictId,trgID))
         {
            id = uint(inv.id);
            profile = pp.profileId;
            dict_id = uint(inv.dictId);
            sourceSlot = 100;
            acceptDrop = true;
            caount = 0;
            _max = uint(int(int((PlayerProfile.getWeightMax() - PlayerProfile.getWeightCurrent()) / 2 / inv.weight) * inv.clip_size));
            _max = Math.min(_max,inv.condition_or_stack as uint);
            _relocateArray.push({
               "profile":profile,
               "id":id,
               "dict_id":dict_id,
               "sourceSlot":sourceSlot,
               "targetSlot":this.index,
               "count":_max
            });
            return true;
         }
         return false;
      }
      
      override public function handleDragStartEvent(param1:DragEvent) : void
      {
         if(this.owner is PaperDoll && Boolean(_data))
         {
            (this.owner as PaperDoll).selectAgeements(this.data.category,this.data.dictId,this.data.one_handed,true);
         }
         this.setState("over");
         this.data = null;
      }
      
      override public function handleDragEndEvent(param1:DragEvent, param2:Boolean) : void
      {
         if(this.owner is PaperDoll)
         {
            (this.owner as PaperDoll).deselectAgeements();
         }
         this.data = param1.dragData;
         if(!param2 && !(param1.dropTarget is PaperDollSlot))
         {
            this.dropSlot();
         }
      }
      
      override public function handleDropEvent(param1:DragEvent) : Boolean
      {
         var _loc7_:uint = 0;
         var _loc8_:* = undefined;
         var _loc9_:int = 0;
         var _loc10_:Object = null;
         var _loc11_:Object = null;
         if(enabled == false || this.highlighted == false || this._highlighted_bad == true)
         {
            return false;
         }
         var _loc2_:PlayerProfile = this.parent.parent as PlayerProfile;
         _relocateArray.length = 0;
         var _loc3_:uint = uint(param1.dragData.id);
         var _loc4_:uint = _loc2_.profileId;
         var _loc5_:uint = uint(param1.dragData.dictId);
         var _loc6_:uint = param1.dragTarget.descriptor;
         if(param1.dropTarget)
         {
            _loc7_ = param1.dropTarget.descriptor;
         }
         else
         {
            _loc7_ = 100;
         }
         trace("PDS:handleDropEvent::",param1.dragTarget,enabled,this.highlighted,this._highlighted_bad,_loc2_._relocateFunction);
         if(param1.dragData.descriptor == 200 && this._highlighted_bad != true && enabled == true && this.highlighted == true)
         {
            _loc9_ = int(param1.dragData.count);
            if(param1.dragData.is_stack)
            {
               _loc9_ = -1;
            }
            if(this.index == 7 || this.index == 10)
            {
               _loc10_ = {
                  "profile":_loc4_,
                  "id":_loc3_,
                  "dict_id":_loc5_,
                  "sourceSlot":_loc6_,
                  "targetSlot":_loc7_,
                  "count":1
               };
               this.trace_relocate(_relocateArray);
            }
            trace("descriptors::",param1.dragTarget.descriptor,param1.dropTarget.descriptor,param1.dragData.descriptor);
            GangShop.buyFunction(_loc2_.profileId,param1.dragData.id,param1.dragData.dictId,param1.dragData.descriptor,param1.dropTarget.descriptor,_loc9_,param1.dragData.cost,param1.dragData.seller);
            dispatchEvent(new Event(DROP_IN));
            return false;
         }
         if(!param1.dragData.is_stack || Boolean(param1.dragData.is_stack) && Boolean(param1.dragData.condition_or_stack < 2))
         {
            _loc11_ = {
               "profile":_loc4_,
               "id":_loc3_,
               "dict_id":_loc5_,
               "sourceSlot":_loc6_,
               "targetSlot":_loc7_,
               "count":1
            };
            _relocateArray = [_loc11_];
            if(this.index != 7 && this.index != 10)
            {
               this.trace_relocate(_relocateArray);
               _loc8_ = _loc2_._relocateFunction(_relocateArray);
            }
            else if(_loc7_ != 100)
            {
               this.trace_relocate(_relocateArray);
               _loc8_ = _loc2_._relocateFunction(_relocateArray);
            }
            else
            {
               this.trace_relocate(_relocateArray);
               _loc8_ = _loc2_._relocateFunction(_relocateArray);
            }
         }
         else if(this._highlighted_bad != true && enabled == true && this.highlighted == true)
         {
            if(Boolean(param1.dropTarget) && !(param1.dragTarget is PaperDollSlot))
            {
               _relocateArray = [{
                  "profile":_loc4_,
                  "id":_loc3_,
                  "dict_id":_loc5_,
                  "sourceSlot":_loc6_,
                  "targetSlot":_loc7_,
                  "count":1
               }];
               this.trace_relocate(_relocateArray);
               _loc8_ = _loc2_._relocateFunction(_relocateArray);
            }
            else
            {
               _relocateArray = [{
                  "profile":_loc4_,
                  "id":_loc3_,
                  "dict_id":_loc5_,
                  "sourceSlot":_loc6_,
                  "targetSlot":_loc7_,
                  "count":param1.dragData.condition_or_stack
               }];
               this.trace_relocate(_relocateArray);
               _loc8_ = _loc2_._relocateFunction(_relocateArray);
            }
         }
         dispatchEvent(new Event(DROP_IN));
         return true;
      }
      
      override public function toString() : String
      {
         return "[PaperDollSlot " + name + "]";
      }
      
      protected function trace_relocate(param1:Array) : void
      {
         trace("trace_relocate",param1.length);
         var _loc2_:int = 0;
         while(_loc2_ < param1.length)
         {
            trace("items is:",param1[_loc2_].profile,param1[_loc2_].id,param1[_loc2_].dict_id,"sr:",param1[_loc2_].sourceSlot,"tg:",param1[_loc2_].targetSlot,param1[_loc2_].count);
            _loc2_++;
         }
      }
      
      override protected function handleMouseDown(param1:MouseEvent) : void
      {
         var _loc2_:MouseEventEx = param1 as MouseEventEx;
         var _loc3_:uint = _loc2_ == null ? 0 : _loc2_.mouseIdx;
         var _loc4_:uint = _loc2_ == null ? 0 : _loc2_.buttonIdx;
         if(DragManager.inDrag() || !enabled || _loc4_ != 0)
         {
            return;
         }
         if(dragEnabled)
         {
            stage.addEventListener(MouseEvent.MOUSE_UP,handleMouseUp,false,0,true);
            stage.addEventListener(MouseEvent.MOUSE_MOVE,handleMouseMove,false,0,true);
            _mouseDownX = mouseX;
            _mouseDownY = mouseY;
         }
      }
      
      protected function onResetClick(param1:Event) : void
      {
         removeEventListener(Event.RENDER,this.onResetClick);
         dispatchEvent(new Event(DROP_IN));
      }
      
      protected function relocate_stack(param1:uint, param2:uint, param3:uint, param4:uint, param5:uint, param6:Object) : void
      {
         var _loc7_:PlayerProfile = this.parent.parent as PlayerProfile;
         var _loc8_:Object = new Object();
         _loc8_.count = param6.condition_or_stack;
         _loc8_.profile = param1;
         _loc8_.id = param2;
         _loc8_.dict_id = param3;
         _loc8_.sourceSlot = param4;
         _loc8_.targetSlot = param5;
         _loc8_.name = param6.name;
         _loc8_.onOK = _loc7_._relocateFunction;
         _loc8_.is_stack = param6.is_stack;
         _loc8_.weight = param6.weight;
         if(param6.clip_size)
         {
            _loc8_.clip_size = param6.clip_size;
         }
         _loc8_.originData = _data;
         var _loc9_:Sprite = param6.messIcon;
         _loc8_.icon = _loc9_;
         Message.showMessage(1,"askr",_loc8_,true);
      }
      
      protected function onSlidreChange(param1:Event) : void
      {
         trace("PDS::onSlidreChange",this.item_count_unlock.value);
         _data.condition_or_stack = int(this.item_count_unlock.value / this.item_count_unlock.snapInterval);
         dispatchEvent(new ButtonEvent(ButtonEvent.CLICK));
         dispatchEvent(new Event(Event.COMPLETE,true));
      }
      
      protected function updateSlot() : void
      {
         var _loc1_:Boolean = false;
         var _loc2_:Number = NaN;
         var _loc3_:Number = NaN;
         var _loc4_:int = 0;
         var _loc5_:int = 0;
         var _loc6_:int = 0;
         var _loc7_:int = 0;
         var _loc8_:TextField = null;
         var _loc9_:TextFormat = null;
         var _loc10_:uint = 0;
         mouseChildren = false;
         if(this.manufacturer_icon)
         {
            if(Boolean(_data) && Boolean(_data.seller_icon))
            {
               if(this.manufacturer_icon.numChildren)
               {
                  this.manufacturer_icon.removeChildAt(0);
               }
               this.manufacturer_icon.addChild(_data.seller_icon);
            }
            else if(this.manufacturer_icon.numChildren)
            {
               this.manufacturer_icon.removeChildAt(0);
            }
         }
         if(_data != null)
         {
            if(_data.enabled != undefined)
            {
               this.disabled = !_data.enabled;
            }
            _loc1_ = Boolean(_data.modifiers) && _data.modifiers.length != 0;
            if(this.hintModifiers)
            {
               this.hintModifiers.visible = _loc1_;
               this.hintModifiers.data = {"name":_data.modifiersHint};
            }
            if(this.slots1)
            {
               this.slots1.visible = _loc1_;
               this.slots1.textField.text = _data.modifiers.length;
               this.slots2.visible = false;
               this.slots1.y = 102;
               this.hintModifiers.y = this.slots1.y - 4;
            }
            if(this.modifierRank)
            {
               this.modifierRank.y = 108;
               this.hintModifiers.y = this.modifierRank.y - 4;
               if(_data.default_modifiers == undefined)
               {
                  _data.default_modifiers = [];
               }
               if(_data.modifiers == undefined)
               {
                  _data.modifiers = [];
               }
               _loc4_ = _data.modifiers.length - _data.default_modifiers.length;
               if(_loc4_)
               {
                  this.modifierRank.gotoAndStop(_loc4_);
                  this.modifierRank.visible = true;
               }
               else
               {
                  this.modifierRank.gotoAndStop(_loc4_);
                  this.modifierRank.visible = false;
               }
            }
            content = _data.icon;
            _loc2_ = 0;
            _loc3_ = 0;
            _loc3_ = Math.min((_width - _loc2_) / _content.width,(_height - _loc2_ - 5) / _content.height,1);
            contentCanvas.scaleX = _loc3_ / scaleX;
            contentCanvas.scaleY = _loc3_ / scaleY;
            if(this.weaponIcon)
            {
               this.weaponIcon.visible = _data.is_weapon;
               this.weaponIcon.gotoAndStop(_data.one_handed == true ? 1 : 2);
            }
            if(this.weaponIcon2)
            {
               this.weaponIcon2.visible = false;
               this.weaponIcon3.visible = false;
            }
            if(this.textField)
            {
               this.textField.text = this.data.name;
               this.textField.x = this.manufacturer_icon.x + this.manufacturer_icon.width + 1;
               this.textField.width = this.background.width - this.textField.x;
               setChildIndex(contentCanvas,getChildIndex(this.textField) - 1);
            }
            if(this.item_count)
            {
               this.item_count.gotoAndStop(this.data.condition_or_stack + 1);
            }
            if(this.txtCount)
            {
               this.txtCount.defaultTextFormat = this.txtCount.getTextFormat();
               setChildIndex(contentCanvas,getChildIndex(this.txtCount) - 1);
               if(_data.is_stack)
               {
                  this.txtCount.text = (_data.clip_size == 1 ? "x" : "") + this.data.condition_or_stack;
               }
               else
               {
                  this.txtCount.text = " ";
               }
            }
            if(this._artifact)
            {
               this._artifact.visible = this._is_art;
               this._artifact.type_textField.text = this._label;
            }
            if(this.item_count_unlock)
            {
               this.item_count_unlock.y = 62;
            }
            if(Boolean(this.item_count_unlock) || Boolean(weapon_icon))
            {
               if(this is PaperDollSlotAmmo)
               {
                  mouseChildren = false;
               }
               else
               {
                  mouseChildren = true;
               }
            }
            if(Boolean(this.item_count_unlock) && isInvalid(InvalidationType.DATA))
            {
               _loc5_ = int(PlayerProfile.getPocketSize());
               this.item_count_unlock.renderer = "ItemUnclokCell";
               this.manufacturer_icon.mouseEnabled = false;
               _loc6_ = int(_data.inventory_count);
               contentCanvas.mouseEnabled = false;
               this.item_count_unlock.removeEventListener(SliderEvent.VALUE_CHANGE,this.onSlidreChange);
               this.item_count_unlock.visible = true;
               this.item_count_unlock.scaleRenders = false;
               this.item_count_unlock.shiftInterval = 0;
               this.item_count_unlock.minimum = 0;
               _loc7_ = int(_data.quick_slot_item_size);
               this.item_count_unlock.maximum = _loc7_ * 5;
               _data.tipText = LocalizationData.getName("backpack") + ": " + Util.styledChar(_data.condition_or_stack,"yellow") + "\n" + LocalizationData.getName("storage") + ": " + Util.styledChar(_loc6_.toString(),"yellow");
               trace("initPockets::",_data.id,_loc5_,"inv::",_loc6_,"pd:",_data.condition_or_stack,_data.quick_slot_item_size,_loc7_,_loc5_);
               this.item_count_unlock.snapInterval = _loc7_;
               this.item_count_unlock.aviable = _loc5_;
               this.item_count_unlock.total = Math.min(_loc6_ * _loc7_,int(_loc5_ / _loc7_) * _loc7_);
               this.item_count_unlock.value = _data.condition_or_stack * _loc7_;
               this.item_count_unlock.invalidateSettings();
               this.item_count_unlock.addEventListener(SliderEvent.VALUE_CHANGE,this.onSlidreChange);
            }
            if(this.background)
            {
               this.background.gotoAndStop(1);
            }
         }
         else
         {
            if(this.modifierRank)
            {
               this.modifierRank.gotoAndStop(1);
               this.modifierRank.visible = false;
            }
            if(this.slots1)
            {
               this.slots1.textField.defaultTextFormat = this.slots1.textField.getTextFormat();
               this.slots1.textField.y = 1;
               this.slots1.visible = false;
               this.slots2.visible = false;
            }
            if(this.weaponIcon)
            {
               this.weaponIcon.visible = false;
            }
            if(Boolean(this.weaponIcon2) && Boolean(this.weaponIcon3))
            {
               if(this._highlighted)
               {
                  this.weaponIcon3.visible = false;
                  this.weaponIcon2.visible = false;
               }
               else if(this._doubleEnabled)
               {
                  this.weaponIcon2.gotoAndStop(2);
                  this.weaponIcon3.visible = false;
                  this.weaponIcon2.visible = true;
               }
               else
               {
                  this.weaponIcon2.gotoAndStop(1);
                  this.weaponIcon3.visible = false;
                  this.weaponIcon2.visible = true;
               }
            }
            if(this.item_count_unlock)
            {
               this.item_count_unlock.visible = false;
            }
            content = null;
            if(this is PaperDollSlotAmmo)
            {
               mouseEnabled = false;
               mouseChildren = false;
            }
            else
            {
               mouseEnabled = true;
               mouseChildren = true;
            }
            if(this.background)
            {
               this.background.gotoAndStop(2);
               _loc8_ = this.background.type_textField;
               _loc9_ = _loc8_.getTextFormat();
               _loc9_.align = this.weaponIcon2 ? TextFormatAlign.LEFT : TextFormatAlign.CENTER;
               _loc8_.defaultTextFormat = _loc9_;
               _loc8_.text = this._label;
               if(this.weaponIcon2)
               {
                  _loc10_ = this.weaponIcon2.currentFrame == 1 ? 18 : 28;
                  _loc8_.x = (this.background.width - _loc8_.textWidth - _loc10_ - 5) / 2;
                  this.weaponIcon2.x = this.background.x + _loc8_.x + _loc8_.textWidth + (this.weaponIcon2.currentFrame == 1 ? 5 : 15);
               }
            }
            if(this.textField)
            {
               this.textField.text = "";
            }
            if(this.txtCount)
            {
               this.txtCount.defaultTextFormat = this.txtCount.getTextFormat();
               this.txtCount.text = " ";
            }
            if(this.item_count)
            {
               this.item_count.gotoAndStop(1);
            }
         }
      }
      
      protected function getStatePrefix() : String
      {
         if(this._selected || this._highlighted)
         {
            return "selected_";
         }
         return this._highlighted_bad ? this.statesHighlightedBad : (this._highlighted || this._selected ? this.statesHighlighted : "");
      }
      
      override protected function setState(param1:String) : void
      {
         var _loc6_:String = null;
         _state = param1;
         var _loc2_:Array = _stateMap[param1];
         var _loc3_:String = this.getStatePrefix();
         if(_loc2_ == null || _loc2_.length == 0)
         {
            return;
         }
         var _loc4_:uint = _loc2_.length;
         var _loc5_:uint = 0;
         while(_loc5_ < _loc4_)
         {
            _loc6_ = _loc3_ + _loc2_[_loc5_];
            if(_labelHash[_loc6_])
            {
               _newFrame = _loc6_;
               invalidateState();
               return;
            }
            _loc5_++;
         }
      }
      
      override protected function configUI() : void
      {
         constraints = new Constraints(this,ConstrainMode.COUNTER_SCALE);
         if(this.pd_selected)
         {
            this.pd_selected.mouseEnabled = false;
         }
         if(this.pd_selected)
         {
            this.pd_selected.mouseEnabled = false;
            if(this._artifact)
            {
               this._artifact.mouseEnabled = false;
            }
         }
         if(this.item_count_unlock)
         {
            this.item_count_unlock.shiftInterval = 1;
            this.item_count_unlock.renderer = "ItemUnclokCell";
            this.item_count_unlock.addEventListener(SliderEvent.VALUE_CHANGE,this.onSlidreChange);
         }
         super.configUI();
         if(this._artifact)
         {
            this._artifact.visible = false;
         }
         if(this.txtCount)
         {
            constraints.addElement("txtCount",this.txtCount,Constraints.RIGHT);
         }
         if(this.txtCount)
         {
            constraints.addElement("txtCount",this.txtCount,Constraints.RIGHT);
         }
         if(this.icon_sprite)
         {
            this.icon_sprite.mouseEnabled = false;
         }
      }
      
      override protected function draw() : void
      {
         var _loc1_:TextField = null;
         var _loc2_:TextFormat = null;
         var _loc3_:uint = 0;
         super.draw();
         if(this._artifact)
         {
            this.background = this._artifact;
         }
         if(isInvalid(InvalidationType.DATA))
         {
            this.updateSlot();
         }
         if(isInvalid(InvalidationType.STATE))
         {
            trace("paperDollSlotState",name,_state,currentLabel,this._selected,this.background);
            if(this.background)
            {
               this.background.gotoAndStop(_data != null || this._highlighted ? 1 : 2);
               if(this.background.currentFrame == 2 && Boolean(this.background.type_textField))
               {
                  _loc1_ = this.background.type_textField;
                  _loc2_ = _loc1_.getTextFormat();
                  _loc2_.align = this.weaponIcon2 ? TextFormatAlign.LEFT : TextFormatAlign.CENTER;
                  _loc1_.defaultTextFormat = _loc2_;
                  _loc1_.text = this._label;
                  if(this.weaponIcon2)
                  {
                     _loc3_ = this.weaponIcon2.currentFrame == 1 ? 18 : 28;
                     _loc1_.x = (this.background.width - _loc1_.textWidth - _loc3_ - 5) / 2;
                     this.weaponIcon2.x = this.background.x + _loc1_.x + _loc1_.textWidth + (this.weaponIcon2.currentFrame == 1 ? 5 : 15);
                  }
               }
               if(this.weaponIcon2)
               {
                  this.weaponIcon2.visible = this.background.currentFrame == 2;
               }
            }
         }
      }
   }
}

