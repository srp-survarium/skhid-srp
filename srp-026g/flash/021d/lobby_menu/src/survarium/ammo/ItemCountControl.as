package survarium.ammo
{
   import flash.display.MovieClip;
   import flash.events.Event;
   import scaleform.clik.controls.NumericStepper;
   import scaleform.clik.events.IndexEvent;
   import survarium.controls.GangShop;
   import survarium.controls.InventoryList;
   import survarium.paperdoll.PaperDollSlot;
   
   public class ItemCountControl extends MovieClip
   {
      
      public var weaponSlot:PaperDollSlot;
      
      public var stepper_backpack:NumericStepper;
      
      public var stepper_storage:NumericStepper;
      
      public var available:uint = 0;
      
      public var index:uint = 0;
      
      protected var _data:Object;
      
      protected var _max:int = 0;
      
      protected var _curernt_storage:int = 0;
      
      public function ItemCountControl()
      {
         super();
         this.stepper_backpack.addEventListener(IndexEvent.INDEX_CHANGE,this.updateSteppers);
         this.stepper_storage.addEventListener(IndexEvent.INDEX_CHANGE,this.updateSteppers);
      }
      
      public function getCount() : int
      {
         if(!this._data)
         {
            return 0;
         }
         return Math.max(0,this._curernt_storage - this._data.condition_or_stack);
      }
      
      public function cancel() : void
      {
         if(this._data)
         {
            this.stepper_backpack.value = this._data.start_stack;
            this._curernt_storage = this._data.condition_or_stack;
            this.stepper_storage.value = this._curernt_storage - this.stepper_backpack.value;
         }
         else
         {
            this.stepper_backpack.value = 0;
            this._curernt_storage = 0;
            this.stepper_storage.value = 0;
         }
      }
      
      public function hasChanged() : Boolean
      {
         return this.stepper_backpack.value != this._data.start_stack || this.stepper_storage.value != this._data.condition_or_stack - this._data.start_stack;
      }
      
      public function setData(param1:Object, param2:Boolean = false) : void
      {
         trace("ICCsetData:",param1,param1.icon,param1.slotId,param1.slot);
         var _loc3_:Object = {
            "name":param1.name,
            "dictId":param1.dictId,
            "category":param1.category,
            "itemId":param1.itemId,
            "slotId":param1.slotId,
            "icon":(param1.icon ? param1.icon.clone() : null),
            "dragIcon":(param1.icon ? param1.icon.clone() : null),
            "is_stack":param1.is_stack,
            "condition_or_stack":param1.condition_or_stack,
            "start_stack":param1.start_stack,
            "properties":param1.properties,
            "clip_size":param1.clip_size,
            "weight":param1.weight,
            "slot":param1.slot,
            "weapon_target":param1.weapon_target,
            "cost":param1.cost,
            "dragEnabled":param1.dragEnabled,
            "clips_in_bag":param1.clips_in_bag
         };
         if(param2)
         {
            this.index = _loc3_.slot;
         }
         this._data = _loc3_;
         if(this._data.condition_or_stack == undefined)
         {
            this._data.condition_or_stack = 0;
         }
         if(this._data.clip_size == undefined)
         {
            this._data.clip_size = 0;
         }
         if(this._data.clips_in_bag == undefined)
         {
            this._data.clips_in_bag = 0;
         }
         this._max = int(int(this.available * this._data.clips_in_bag) * this._data.clip_size);
         trace("maxItems::",this._max,this.available,this._data.clips_in_bag,"|",this.available * this._data.clips_in_bag,this._data.clip_size);
         if(!this._max)
         {
            trace("NO AmmoElement::",this.index,this._max,this.available,this._data.clip_size,this._data.weight,this._data.clips_in_bag);
         }
         var _loc4_:int = GangShop.getInstance().getItemPrice(this._data.dictId) * this._data.clip_size;
         if(this._data.icon)
         {
            this.weaponSlot.data = this._data;
         }
         else
         {
            this.weaponSlot.data = null;
         }
         this.stepper_storage.minimum = this._data.condition_or_stack;
         this.stepper_storage.maximum = _loc4_ == 0 ? InventoryList.MAX_FREE_ITEMS_COUNT : uint.MAX_VALUE;
         this.stepper_storage.stepSize = this._data.clip_size == 0 ? 1 : Number(this._data.clip_size);
         this.stepper_backpack.minimum = 0;
         this.stepper_backpack.maximum = this._max;
         this.stepper_backpack.stepSize = this._data.clip_size == 0 ? 1 : Number(this._data.clip_size);
         trace("select_new_values::",this.stepper_storage.minimum,this.stepper_storage.maximum,this.stepper_backpack.stepSize,this.stepper_storage.value,this._data.condition_or_stack,this._data.start_stack);
         this._curernt_storage = this._data.condition_or_stack;
         this.stepper_storage.removeEventListener(IndexEvent.INDEX_CHANGE,this.updateSteppers);
         this.stepper_backpack.value = this._data.start_stack;
         this.stepper_storage.addEventListener(IndexEvent.INDEX_CHANGE,this.updateSteppers);
         this.stepper_backpack.invalidateData();
         trace("set_stepper_value::",this._curernt_storage,this.stepper_backpack.value,this._curernt_storage - this.stepper_backpack.value);
         this.stepper_storage.minimum = Math.max(0,this._data.condition_or_stack - this.stepper_backpack.value);
         this.stepper_storage.value = this._curernt_storage - this.stepper_backpack.value;
         this.stepper_storage.validateNow();
         dispatchEvent(new Event(Event.CHANGE));
      }
      
      public function getData() : Object
      {
         return this._data;
      }
      
      protected function updateSteppers(param1:IndexEvent) : void
      {
         this.stepper_storage.minimum = Math.max(0,this._data.condition_or_stack - this.stepper_backpack.value);
         if(param1.target == this.stepper_backpack)
         {
            trace("ICCupdate_stepper_backpack::",this._curernt_storage - this.stepper_backpack.value);
            this.stepper_storage.value = this._curernt_storage - this.stepper_backpack.value;
            this._curernt_storage = Math.max(this._curernt_storage,this.stepper_backpack.value);
         }
         else
         {
            trace("ICCupdate_stepper_storage::",this.stepper_storage.value,this.stepper_backpack.value);
            this._curernt_storage = this.stepper_storage.value + this.stepper_backpack.value;
         }
         dispatchEvent(new Event(Event.CHANGE));
         trace("ICCsetStepperValue::",this._curernt_storage,this.stepper_backpack.value,this.stepper_storage.maximum,this.stepper_storage.minimum);
      }
   }
}

