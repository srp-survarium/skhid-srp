package survarium.controls
{
   import flash.display.DisplayObject;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import scaleform.clik.constants.InputValue;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.constants.NavigationCode;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.DragSlot;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.data.ListData;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.ComponentEvent;
   import scaleform.clik.events.DragEvent;
   import scaleform.clik.events.InputEvent;
   import scaleform.clik.interfaces.IListItemRenderer;
   import scaleform.clik.interfaces.IToolTip;
   import scaleform.clik.managers.DragManager;
   import scaleform.clik.ui.InputDetails;
   import scaleform.gfx.MouseEventEx;
   import survarium.Util;
   import survarium.data.LocalizationData;
   
   public class InventoryItemRenderer extends DragSlot implements IListItemRenderer, IToolTip
   {
      
      public var lockDragStateChange:Boolean = false;
      
      public var constraintsDisabled:Boolean = false;
      
      public var preventAutosizing:Boolean = false;
      
      public var allowDeselect:Boolean = true;
      
      public var modifierRank:MovieClip;
      
      public var lock:MovieClip;
      
      public var textFieldLock:TextField;
      
      protected var _index:uint = 0;
      
      protected var _textFields_:Array;
      
      protected var _propFields_:Array;
      
      protected var _label:String;
      
      protected var _descr:String;
      
      protected var _selectable:Boolean = true;
      
      protected var _selected:Boolean = false;
      
      protected var _autoSize:String = "none";
      
      protected var _pressedByKeyboard:Boolean = false;
      
      protected var _owner:UIComponent = null;
      
      protected var _mouseDown:int = 0;
      
      public var textField:TextField;
      
      public var count_text:TextField;
      
      public var state_icon:MovieClip;
      
      public var btn_profile:Button;
      
      public var btn_repair:Button;
      
      public var btn_buy:Button;
      
      public var background:MovieClip;
      
      public var D1:TextField;
      
      public var D2:TextField;
      
      public var progress:ProgressIndicator;
      
      public var manufacturer_icon:MovieClip;
      
      public var price_back:Sprite;
      
      public var textFieldLock2:TextField;
      
      public var lock_mc:MovieClip;
      
      public var glow:MovieClip;
      
      public var weaponIcon:MovieClip;
      
      public var hintButton:Button;
      
      public var hintModifiers:Button;
      
      public var equppedTextfield:TextField;
      
      protected var statesDefault:Vector.<String> = Vector.<String>([""]);
      
      protected var statesSelected:Vector.<String> = Vector.<String>(["selected_",""]);
      
      public function InventoryItemRenderer()
      {
         super();
         buttonMode = true;
      }
      
      override protected function initialize() : void
      {
         super.initialize();
         tabEnabled = true;
         descriptor = 100;
      }
      
      override public function get enabled() : Boolean
      {
         return super.enabled;
      }
      
      override public function set enabled(param1:Boolean) : void
      {
         var _loc2_:String = null;
         super.enabled = param1;
         mouseChildren = true;
         mouseEnabled = true;
         if(super.enabled)
         {
            _loc2_ = _displayFocus || Boolean(_focused) ? "over" : "up";
         }
         else
         {
            _loc2_ = "disabled";
         }
         this.setState(_loc2_);
      }
      
      override public function set y(param1:Number) : void
      {
         super.y = param1;
         this.updateGlow();
      }
      
      private function updateGlow() : void
      {
         var _loc1_:Sprite = null;
         var _loc2_:Number = NaN;
         if(parent)
         {
            if(Boolean(_data) && Boolean(_data.isNew))
            {
               _loc1_ = parent.parent.mask as Sprite;
               _loc2_ = parent.parent.scaleY;
               if(y < _loc1_.height * _loc2_)
               {
                  if(Boolean(this.glow) && Boolean(this.glow.currentFrame == 1) || this.glow.currentFrame == this.glow.totalFrames)
                  {
                     this.glow.gotoAndPlay(2);
                  }
               }
               if(y + height - 5 < _loc1_.height * _loc2_)
               {
                  _data.isNew = false;
                  _data.showed = true;
                  dispatchEvent(new Event(GangShop.NEW_ITEMS_COUNT_CHANGED,true));
               }
            }
            else if(isInvalid(InvalidationType.DATA) && this.glow.currentFrame != 1 && !_data.showed)
            {
               this.glow.gotoAndStop(1);
            }
         }
      }
      
      public function get selectable() : Boolean
      {
         return this._selectable;
      }
      
      public function set selectable(param1:Boolean) : void
      {
         this._selectable = param1;
      }
      
      override public function get focusable() : Boolean
      {
         return _focusable;
      }
      
      override public function set focusable(param1:Boolean) : void
      {
      }
      
      public function get owner() : UIComponent
      {
         return this._owner;
      }
      
      public function set owner(param1:UIComponent) : void
      {
         this._owner = param1;
      }
      
      public function get state() : String
      {
         return _state;
      }
      
      public function get selected() : Boolean
      {
         return this._selected;
      }
      
      public function set selected(param1:Boolean) : void
      {
         var _loc2_:Boolean = false;
         if(this._selected == param1)
         {
            return;
         }
         this._selected = param1;
         if(this.enabled)
         {
            if(!_focused)
            {
               this.setState("up");
            }
            else
            {
               this.setState("selecting");
            }
            if(this.owner)
            {
               _loc2_ = this._selected && this.owner != null && this.checkOwnerFocused();
               this.setState(_loc2_ ? "selecting" : "up");
               displayFocus = _loc2_;
            }
         }
         else
         {
            this.setState("disabled");
         }
         validateNow();
         dispatchEvent(new Event(Event.SELECT));
      }
      
      public function get label() : String
      {
         return this._label;
      }
      
      public function set label(param1:String) : void
      {
         if(this._label == param1)
         {
            return;
         }
         this._label = param1;
         invalidateData();
      }
      
      override public function get data() : Object
      {
         return _data;
      }
      
      override public function set data(param1:Object) : void
      {
         _data = param1;
         invalidateData();
      }
      
      public function get autoSize() : String
      {
         return this._autoSize;
      }
      
      public function set autoSize(param1:String) : void
      {
         if(param1 == this._autoSize)
         {
            return;
         }
         this._autoSize = param1;
         invalidateData();
      }
      
      public function get index() : uint
      {
         return this._index;
      }
      
      public function set index(param1:uint) : void
      {
         this._index = param1;
      }
      
      override public function set content(param1:Sprite) : void
      {
         if(_content === param1)
         {
            return;
         }
         if(_content)
         {
            if(contentCanvas.contains(_content))
            {
               contentCanvas.removeChild(_content);
            }
         }
         _content = param1;
         if(_content == null)
         {
            return;
         }
         if(_content != this)
         {
            _content.x = 0;
            _content.y = 0;
            contentCanvas.addChild(_content);
            _content.mouseChildren = false;
         }
         contentCanvas.x = 4;
         contentCanvas.mouseChildren = false;
         contentCanvas.mouseEnabled = false;
         var _loc2_:Sprite = getChildByName("spriteAnchor") as Sprite;
         if(_loc2_)
         {
            _loc2_.x = 0;
            _loc2_.y = 8;
            _loc2_.addChild(contentCanvas);
            _loc2_.mouseEnabled = false;
         }
      }
      
      private function onContentAdded(param1:Event) : void
      {
         trace("onContentAdded::",param1.target,param1.currentTarget,param1.target.parent);
         _content.removeEventListener(Event.ADDED_TO_STAGE,this.onContentAdded);
      }
      
      override public function handleInput(param1:InputEvent) : void
      {
         if(param1.isDefaultPrevented())
         {
            return;
         }
         var _loc2_:InputDetails = param1.details;
         var _loc3_:uint = _loc2_.controllerIndex;
         switch(_loc2_.navEquivalent)
         {
            case NavigationCode.ENTER:
               if(_loc2_.value == InputValue.KEY_DOWN)
               {
                  this.handlePress(_loc3_);
                  param1.handled = true;
               }
               else if(_loc2_.value == InputValue.KEY_UP)
               {
                  if(this._pressedByKeyboard)
                  {
                     this.handleRelease(_loc3_);
                     param1.handled = true;
                  }
               }
         }
      }
      
      public function setListData(param1:ListData) : void
      {
         this.index = param1.index;
         this.selected = param1.selected;
      }
      
      public function setData(param1:Object) : void
      {
         this.data = param1;
         this.manufacturer_icon.visible = param1 != null;
         if(Boolean(this.manufacturer_icon) && Boolean(_data) && Boolean(_data.seller_icon))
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
      
      override public function toString() : String
      {
         return "[Srv InventoryItemRenderer " + this.index + ", " + name + "]";
      }
      
      public function onBtnDown(param1:*) : void
      {
         param1.stopPropagation();
      }
      
      public function initDrag() : void
      {
         if(DragManager.inDrag() || !this.enabled)
         {
            return;
         }
         if(this.data != null)
         {
            stage.addEventListener(MouseEvent.MOUSE_MOVE,this.handleMouseMove,false,0,true);
            _mouseDownX = mouseX;
            _mouseDownY = mouseY;
         }
      }
      
      override public function handleDropEvent(param1:DragEvent) : Boolean
      {
         return false;
      }
      
      override public function handleDragStartEvent(param1:DragEvent) : void
      {
         trace("dragStartIIR:");
      }
      
      override public function handleDragEndEvent(param1:DragEvent, param2:Boolean) : void
      {
         if(param2)
         {
         }
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         tabEnabled = _focusable && this.enabled && tabEnabled;
         mouseChildren = tabChildren = true;
         if(this.background)
         {
            this.background.mouseEnabled = false;
         }
         addEventListener(MouseEvent.ROLL_OVER,this.handleMouseRollOver,false,0,true);
         addEventListener(MouseEvent.ROLL_OUT,this.handleMouseRollOut,false,0,true);
         addEventListener(MouseEvent.MOUSE_DOWN,this.handleMouseDown,false,0,true);
         addEventListener(MouseEvent.CLICK,this.handleMouseUp,false,0,true);
         addEventListener(MouseEvent.DOUBLE_CLICK,this.handleMouseUp,false,0,true);
         addEventListener(InputEvent.INPUT,this.handleInput,false,0,true);
         focusTarget = this.owner;
         _focusable = tabEnabled = false;
         doubleClickEnabled = true;
         mouseChildren = true;
         buttonMode = true;
         tabEnabled = true;
         doubleClickEnabled = true;
         if(this.hintButton)
         {
            this.hintButton.tooltipRendererName = "SrvProfileTipRendererStyled";
         }
         if(this.hintModifiers)
         {
            this.hintModifiers.tooltipRendererName = "SrvProfileTipRendererStyled";
         }
      }
      
      override protected function cleanupDragListeners() : void
      {
         stage.removeEventListener(MouseEvent.MOUSE_MOVE,this.handleMouseMove,false);
         _mouseDownX = undefined;
         _mouseDownY = undefined;
      }
      
      override protected function handleMouseMove(param1:MouseEvent) : void
      {
         var _loc2_:DragEvent = null;
         if(mouseX > _mouseDownX + 3 || mouseX < _mouseDownX - 3 || mouseY > _mouseDownY + 3 || mouseY < _mouseDownY - 3)
         {
            this.cleanupDragListeners();
            if(!dragEnabled)
            {
               return;
            }
            _loc2_ = new DragEvent(DragEvent.DRAG_START,_data,this,null,_content);
            dispatchEvent(_loc2_);
            this.handleDragStartEvent(_loc2_);
         }
      }
      
      override protected function draw() : void
      {
         if(isInvalid(InvalidationType.DATA))
         {
            if(Boolean(_data) && _data.dragEnabled != undefined)
            {
               dragEnabled = _data.dragEnabled;
            }
         }
         if(isInvalid(InvalidationType.STATE))
         {
            if(_newFrame)
            {
               gotoAndPlay(_newFrame);
               _newFrame = null;
            }
            this.updateAfterStateChange();
            dispatchEvent(new ComponentEvent(ComponentEvent.STATE_CHANGE));
            invalidate(InvalidationType.DATA);
         }
         if(isInvalid(InvalidationType.DATA))
         {
            this.updateText();
            this.updateGlow();
         }
      }
      
      protected function checkOwnerFocused() : Boolean
      {
         var _loc2_:Object = null;
         var _loc1_:Boolean = false;
         if(this.owner != null)
         {
            _loc1_ = this._owner.focused != 0;
            if(_loc1_ == 0)
            {
               _loc2_ = this._owner.focusTarget;
               if(_loc2_ != null)
               {
                  _loc1_ = _loc2_ != 0;
               }
            }
         }
         return _loc1_;
      }
      
      protected function calculateWidth() : Number
      {
         return actualWidth;
      }
      
      protected function alignForAutoSize() : void
      {
         var _loc1_:Number = NaN;
         var _loc3_:Number = NaN;
         var _loc4_:Number = NaN;
         if(!initialized || this._autoSize == TextFieldAutoSize.NONE || this.textField == null)
         {
            return;
         }
         _loc1_ = _width;
         var _loc2_:Number = _width = this.calculateWidth();
         switch(this._autoSize)
         {
            case TextFieldAutoSize.RIGHT:
               _loc3_ = x + _loc1_;
               x = _loc3_ - _loc2_;
               break;
            case TextFieldAutoSize.CENTER:
               _loc4_ = x + _loc1_ * 0.5;
               x = _loc4_ - _loc2_ * 0.5;
         }
      }
      
      protected function updateText() : void
      {
         var _loc1_:Boolean = false;
         var _loc2_:String = null;
         var _loc3_:int = 0;
         if(this.count_text)
         {
            this.count_text.defaultTextFormat = this.count_text.getTextFormat();
         }
         if(this.equppedTextfield)
         {
            this.equppedTextfield.defaultTextFormat = this.equppedTextfield.getTextFormat();
         }
         if(_data != null)
         {
            _loc1_ = _data.canBuy != undefined;
            if(this.textField)
            {
               _loc2_ = _data.name;
               this.textField.x = this.manufacturer_icon.numChildren ? 24 + (_loc2_.length > 20 ? 0 : 2) : 4;
               this.textField.width = this.manufacturer_icon.numChildren ? 150 : 170;
               this.textField.text = _loc2_;
               this.textField.mouseEnabled = false;
            }
            if(this.price_back)
            {
               this.price_back.visible = _loc1_ || Boolean(_data) && Boolean(_data.is_stack);
            }
            if(this.count_text)
            {
               this.count_text.mouseEnabled = false;
            }
            if(this.progress)
            {
               this.progress.mouseEnabled = false;
            }
            this.manufacturer_icon.mouseEnabled = this.textFieldLock2.mouseEnabled = this.textFieldLock.mouseEnabled = false;
            this.manufacturer_icon.mouseChildren = false;
            this.lock.mouseEnabled = false;
            if(this.glow)
            {
               this.glow.mouseEnabled = false;
               this.glow.mouseChildren = false;
            }
            if(this.price_back)
            {
               this.price_back.mouseEnabled = false;
            }
            if(this.state_icon)
            {
               this.state_icon.visible = true;
            }
            if(this.count_text)
            {
               this.count_text.visible = true;
            }
            if(this.weaponIcon)
            {
               this.weaponIcon.visible = _data.is_weapon;
               this.weaponIcon.gotoAndStop(_data.one_handed == true ? 1 : 2);
            }
            if(_loc1_)
            {
               if(this.hintModifiers)
               {
                  this.hintModifiers.visible = false;
               }
               if(this.modifierRank)
               {
                  this.modifierRank.gotoAndStop(1);
                  this.modifierRank.visible = false;
               }
               if(this.equppedTextfield)
               {
                  this.equppedTextfield.text = " ";
               }
               this.state_icon.gotoAndStop(1);
               this.state_icon.mouseEnabled = false;
               this.count_text.mouseEnabled = false;
               this.lock.visible = !_data.canBuy;
               this.lock_mc.visible = this.textFieldLock2.visible = this.textFieldLock.visible = this.lock.visible;
               if(this.hintButton)
               {
                  this.hintButton.alpha = 0;
                  this.hintButton.visible = this.lock.visible;
                  this.hintButton.data = {"name":LocalizationData.getName(_data.lock_text) + " \"" + Util.styledChar(_data.lock_text2,"yellow") + "\""};
               }
               this.textFieldLock2.text = _data.lock_text2;
               dragEnabled = !this.lock.visible;
               if(Boolean(_data.is_stack) && Boolean(_data.clip_size))
               {
                  this.count_text.text = String(_data.cost);
               }
               else
               {
                  this.count_text.text = _data.cost;
               }
               this.state_icon.x = this.count_text.x + (this.count_text.width - this.count_text.textWidth) - this.state_icon.width - 5;
            }
            else
            {
               if(this.equppedTextfield)
               {
                  this.equppedTextfield.text = _data.equipped ? LocalizationData.getName("equipped") : " ";
               }
               if(this.modifierRank)
               {
                  this.modifierRank.y = _loc1_ ? 82 : 108;
                  this.hintModifiers.y = this.modifierRank.y - 4;
                  if(_data.default_modifiers == undefined)
                  {
                     _data.default_modifiers = [];
                  }
                  if(_data.modifiers == undefined)
                  {
                     _data.modifiers = [];
                  }
                  _loc3_ = _data.modifiers.length - _data.default_modifiers.length;
                  if(_loc3_)
                  {
                     this.modifierRank.gotoAndStop(_loc3_);
                     this.modifierRank.visible = true;
                  }
                  else
                  {
                     this.modifierRank.gotoAndStop(_loc3_);
                     this.modifierRank.visible = false;
                  }
                  if(this.hintModifiers)
                  {
                     this.hintModifiers.visible = this.modifierRank.visible;
                     if(!this.hintModifiers.data || this.hintModifiers.data.name != _data.modifiersHint)
                     {
                        this.hintModifiers.data = {"name":_data.modifiersHint};
                     }
                  }
               }
               this.state_icon.mouseEnabled = false;
               this.lock.visible = false;
               dragEnabled = true;
               this.lock_mc.visible = this.textFieldLock2.visible = this.textFieldLock.visible = this.lock.visible;
               if(this.hintButton)
               {
                  this.hintButton.visible = false;
               }
               this.textFieldLock2.text = this.textFieldLock.text = "";
               if(this.count_text)
               {
                  if(_data.is_stack)
                  {
                     this.state_icon.gotoAndStop(3);
                  }
                  else
                  {
                     this.state_icon.gotoAndStop(5);
                  }
                  if(_data.is_stack)
                  {
                     if(this.progress)
                     {
                        this.progress.visible = false;
                     }
                     this.count_text.text = "x" + String(_data.condition_or_stack);
                  }
                  else
                  {
                     if(this.progress)
                     {
                        this.progress.value = 100;
                     }
                     this.count_text.text = " ";
                  }
                  this.state_icon.x = this.count_text.x + (this.count_text.width - this.count_text.textWidth) - this.state_icon.width - 8;
               }
            }
            if(_data.icon != null)
            {
               this.content = _data.icon;
            }
         }
         else
         {
            if(this.equppedTextfield)
            {
               this.equppedTextfield.text = " ";
            }
            if(this.hintButton)
            {
               this.hintButton.alpha = 0;
               this.hintButton.visible = false;
            }
            if(this.weaponIcon)
            {
               this.weaponIcon.visible = false;
            }
            if(this.modifierRank)
            {
               this.modifierRank.gotoAndStop(1);
               this.modifierRank.visible = false;
            }
            this.content = null;
            if(this.glow.currentFrame != 1)
            {
               this.glow.gotoAndStop(1);
            }
            if(this.price_back)
            {
               this.price_back.visible = false;
            }
            if(this.state_icon)
            {
               this.state_icon.visible = false;
            }
            if(this.count_text)
            {
               this.count_text.visible = false;
            }
            this.lock.visible = false;
            this.textFieldLock2.visible = false;
            this.textFieldLock.visible = false;
            this.lock_mc.visible = false;
         }
      }
      
      override protected function changeFocus() : void
      {
         if(!this.enabled)
         {
            return;
         }
         this.setState(Boolean(_focused) || _displayFocus ? "over" : "out");
         if(this._pressedByKeyboard && !_focused)
         {
            this._pressedByKeyboard = false;
         }
      }
      
      override protected function handleMouseRollOver(param1:MouseEvent) : void
      {
         var _loc2_:MouseEventEx = param1 as MouseEventEx;
         var _loc3_:uint = _loc2_ == null ? 0 : _loc2_.mouseIdx;
         if(param1.buttonDown)
         {
            dispatchEvent(new ButtonEvent(ButtonEvent.DRAG_OVER));
            if(!this.enabled)
            {
               return;
            }
            if(this.lockDragStateChange && Boolean(this._mouseDown << _loc3_ & 1))
            {
               return;
            }
            if(Boolean(_focused) || _displayFocus)
            {
               this.setState("down");
            }
            else
            {
               this.setState("over");
            }
         }
         else
         {
            if(!this.enabled)
            {
               return;
            }
            if(!(Boolean(_focused) || _displayFocus))
            {
               this.setState("over");
            }
         }
      }
      
      protected function removeGlow() : void
      {
         if(Boolean(_data) && Boolean(_data.isNew == true) && this.glow.currentFrame != 1)
         {
            _data.isNew = false;
            this.glow.gotoAndStop(1);
         }
      }
      
      override protected function handleMouseRollOut(param1:MouseEvent) : void
      {
         var _loc2_:MouseEventEx = param1 as MouseEventEx;
         var _loc3_:uint = _loc2_ == null ? 0 : _loc2_.mouseIdx;
         if(param1.buttonDown)
         {
            dispatchEvent(new ButtonEvent(ButtonEvent.DRAG_OUT));
            if(Boolean(this._mouseDown & 1 << _loc3_))
            {
               if(stage != null)
               {
                  stage.addEventListener(MouseEvent.MOUSE_UP,this.handleReleaseOutside,false,0,true);
               }
            }
            if(this.lockDragStateChange || !this.enabled)
            {
               return;
            }
            if(Boolean(_focused) || _displayFocus)
            {
               this.setState("release");
            }
            else
            {
               this.setState("out");
            }
         }
         else
         {
            if(!this.enabled)
            {
               return;
            }
            if(!(Boolean(_focused) || _displayFocus))
            {
               this.setState("out");
            }
         }
      }
      
      override protected function handleMouseDown(param1:MouseEvent) : void
      {
         var _loc5_:ButtonEvent = null;
         var _loc2_:MouseEventEx = param1 as MouseEventEx;
         var _loc3_:uint = _loc2_ == null ? 0 : _loc2_.mouseIdx;
         var _loc4_:uint = _loc2_ == null ? 0 : _loc2_.buttonIdx;
         this._mouseDown |= 1 << _loc3_;
         if(this.enabled)
         {
            this.setState("down");
            this.initDrag();
            _loc5_ = new ButtonEvent(ButtonEvent.PRESS,true,false,_loc3_,_loc4_,false,false);
            dispatchEvent(_loc5_);
         }
      }
      
      override protected function handleMouseUp(param1:MouseEvent) : void
      {
         if(!this.enabled)
         {
            return;
         }
         var _loc2_:MouseEventEx = param1 as MouseEventEx;
         var _loc3_:uint = _loc2_ == null ? 0 : _loc2_.mouseIdx;
         var _loc4_:uint = _loc2_ == null ? 0 : _loc2_.buttonIdx;
         this._mouseDown ^= 1 << _loc3_;
         this.setState("release");
         this.cleanupDragListeners();
         var _loc5_:ButtonEvent = new ButtonEvent(ButtonEvent.CLICK,true,false,_loc3_,_loc4_,false,false);
         dispatchEvent(_loc5_);
      }
      
      protected function handleReleaseOutside(param1:MouseEvent) : void
      {
         if(contains(param1.target as DisplayObject))
         {
            return;
         }
         var _loc2_:MouseEventEx = param1 as MouseEventEx;
         var _loc3_:uint = _loc2_ == null ? 0 : _loc2_.mouseIdx;
         var _loc4_:uint = _loc2_ == null ? 0 : _loc2_.buttonIdx;
         if(_loc4_ != 0)
         {
            return;
         }
         stage.removeEventListener(MouseEvent.MOUSE_UP,this.handleReleaseOutside,false);
         this._mouseDown ^= 1 << _loc3_;
         dispatchEvent(new ButtonEvent(ButtonEvent.RELEASE_OUTSIDE));
         if(!this.enabled)
         {
            return;
         }
         var _loc5_:DragEvent = new DragEvent(DragEvent.DRAG_END,_data,this,null,_content);
         dispatchEvent(_loc5_);
         if(this.lockDragStateChange)
         {
            if(Boolean(_focused) || _displayFocus)
            {
               this.setState("release");
            }
            else
            {
               this.setState("kb_release");
            }
         }
      }
      
      protected function handlePress(param1:uint = 0) : void
      {
         if(!this.enabled)
         {
            return;
         }
         this._pressedByKeyboard = true;
         this.setState("down");
         var _loc2_:ButtonEvent = new ButtonEvent(ButtonEvent.PRESS,true,false,param1,0,true,false);
         dispatchEvent(_loc2_);
      }
      
      protected function handleRelease(param1:uint = 0) : void
      {
         if(!this.enabled)
         {
            return;
         }
         this.setState("release");
         this._pressedByKeyboard = false;
         var _loc2_:ButtonEvent = new ButtonEvent(ButtonEvent.CLICK,true,false,param1,0,true,false);
         dispatchEvent(_loc2_);
      }
      
      override protected function setState(param1:String) : void
      {
         var _loc6_:String = null;
         var _loc7_:uint = 0;
         var _loc8_:uint = 0;
         var _loc9_:String = null;
         _state = param1;
         var _loc2_:Vector.<String> = this.getStatePrefixes();
         var _loc3_:Array = _stateMap[param1];
         if(_loc3_ == null || _loc3_.length == 0)
         {
            return;
         }
         var _loc4_:uint = _loc2_.length;
         var _loc5_:uint = 0;
         while(_loc5_ < _loc4_)
         {
            _loc6_ = _loc2_[_loc5_];
            _loc7_ = _loc3_.length;
            _loc8_ = 0;
            while(_loc8_ < _loc7_)
            {
               _loc9_ = _loc6_ + _loc3_[_loc8_];
               if(_labelHash[_loc9_])
               {
                  _newFrame = _loc9_;
                  invalidateState();
                  return;
               }
               _loc8_++;
            }
            _loc5_++;
         }
      }
      
      protected function getStatePrefixes() : Vector.<String>
      {
         return this._selected ? this.statesSelected : this.statesDefault;
      }
      
      protected function updateAfterStateChange() : void
      {
         if(!initialized)
         {
            return;
         }
         if(constraints != null && !this.constraintsDisabled && this.textField != null)
         {
            constraints.updateElement("textField",this.textField);
         }
      }
   }
}

